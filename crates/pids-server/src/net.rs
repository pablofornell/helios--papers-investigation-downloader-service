//! HTTP clients, and the rule that a link from a stranger never reaches a private network.
//!
//! PDFs of web papers can be on any host, so a link could point to a device in the network
//! of the server. Every address is checked: the names in the DNS resolver of the client (the
//! address that is checked is the address that is used) and the hosts that are addresses
//! already in [`check_link`], for each redirect again.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{HeaderMap, LOCATION, RETRY_AFTER};
use reqwest::{Client, ClientBuilder, Response, redirect};
use url::{Host, Url};

/// No name, address or link of a person: the same for every installation.
pub const USER_AGENT: &str = concat!("PIDS/", env!("CARGO_PKG_VERSION"), " (paper downloader)");
pub const MAX_REDIRECTS: usize = 10;
/// A longer pause than this is not believed.
const LONGEST_PAUSE: u64 = 60 * 60;

/// What all clients have in common. No proxy from the environment: it would resolve the
/// names itself.
pub fn client() -> ClientBuilder {
    Client::builder()
        .user_agent(USER_AGENT)
        .no_proxy()
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
}

/// The seconds of a `Retry-After` header, one hour at most. A date counts as none.
pub fn retry_after(headers: &HeaderMap) -> Option<u64> {
    let text = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    // A number that is too large for the type is also more than the limit.
    digits.then(|| text.parse().unwrap_or(u64::MAX).min(LONGEST_PAUSE))
}

// ---- addresses ----

/// Whether an address is on the public internet.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !matches!(
        (a, b, c),
        (0 | 10 | 127 | 224..=255, _, _)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 168, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (198, 18..=19, _)
            | (198, 51, 100)
            | (203, 0, 113)
    )
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let embedded = || {
        let [.., a, b, c, d] = ip.octets();
        Ipv4Addr::new(a, b, c, d)
    };
    match s {
        // An IPv4 address in another form: the IPv4 address counts.
        [0, 0, 0, 0, 0, 0xffff, ..] | [0x64, 0xff9b, 0, 0, 0, 0, ..] => is_public_v4(embedded()),
        // Teredo, ORCHID, documentation and 6to4.
        [0x2001, 0..=0x1ff, ..] | [0x2001, 0xdb8, ..] | [0x2002, ..] | [0x3fff, 0..=0xfff, ..] => {
            false
        }
        // Only this block is in use for public hosts.
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

/// Where a client may connect to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Public addresses only.
    Public,
    /// Also this computer. For tests; the configuration cannot ask for it.
    PublicAndLoopback,
    /// Any address: only for a server that the configuration names.
    Any,
}

impl Reach {
    fn allows(self, ip: IpAddr) -> bool {
        match self {
            Self::Public => is_public(ip),
            Self::PublicAndLoopback => is_public(ip) || ip.is_loopback(),
            Self::Any => true,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the name belongs to no public address")]
struct Forbidden;

struct GuardedResolver(Reach);

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let reach = self.0;
        Box::pin(async move {
            let found: Vec<SocketAddr> =
                tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            let some = !found.is_empty();
            let allowed: Vec<_> = found.into_iter().filter(|a| reach.allows(a.ip())).collect();
            if some && allowed.is_empty() {
                return Err(Forbidden.into());
            }
            Ok(Box::new(allowed.into_iter()) as Addrs)
        })
    }
}

// ---- downloads ----

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("The link is not an http or https link to a server.")]
    NotWeb,
    #[error("The link contains a user name or a password.")]
    Credentials,
    #[error("The link leads to an address that is not on the public internet.")]
    Forbidden,
    #[error("The link leads to another server than arXiv.")]
    OtherServer,
    #[error("PIDS does not request pages of Google Scholar.")]
    Scholar,
    #[error("The server redirects too often.")]
    Redirects,
    #[error("The server sent a redirect without a usable address.")]
    BadRedirect,
}

#[derive(Debug)]
pub enum OpenError {
    Link(LinkError),
    /// The server did not answer. The error has no URL.
    Network(reqwest::Error),
}

/// Checks everything of a link from a stranger that can be checked without the network.
pub fn check_link(url: &Url, reach: Reach) -> Result<(), LinkError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(LinkError::NotWeb);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(LinkError::Credentials);
    }
    // The resolver does not see a host that is an address already.
    let ip = match url.host() {
        None => return Err(LinkError::NotWeb),
        Some(Host::Domain(name)) if name.starts_with("scholar.google.") => {
            return Err(LinkError::Scholar);
        }
        Some(Host::Domain(_)) => return Ok(()),
        Some(Host::Ipv4(ip)) => IpAddr::V4(ip),
        Some(Host::Ipv6(ip)) => IpAddr::V6(ip),
    };
    if reach.allows(ip) {
        Ok(())
    } else {
        Err(LinkError::Forbidden)
    }
}

/// What a server answered.
#[derive(Debug)]
pub enum Hop {
    To(Url),
    Answer(Response),
}

/// Opens PDF downloads from one kind of source.
#[derive(Clone)]
pub struct Downloader {
    client: Client,
    reach: Reach,
    /// All hops must stay on the server of the first link.
    one_server: bool,
}

impl Downloader {
    pub fn new(
        reach: Reach,
        one_server: bool,
        idle: Duration,
        total: Duration,
    ) -> Result<Self, reqwest::Error> {
        let client = client()
            .dns_resolver(GuardedResolver(reach))
            .read_timeout(idle)
            .timeout(total)
            .build()?;
        Ok(Self {
            client,
            reach,
            one_server,
        })
    }

    /// [`check_link`] for this client.
    pub fn check(&self, url: &Url) -> Result<(), LinkError> {
        check_link(url, self.reach)
    }

    /// Requests `at`, which is `first` or a redirect that started there. The answer can
    /// have any status.
    pub async fn get(&self, first: &Url, at: &Url) -> Result<Hop, OpenError> {
        self.check(at).map_err(OpenError::Link)?;
        if self.one_server && at.origin() != first.origin() {
            return Err(OpenError::Link(LinkError::OtherServer));
        }
        let response = self.client.get(at.clone()).send().await.map_err(|e| {
            if is_forbidden(&e) {
                OpenError::Link(LinkError::Forbidden)
            } else {
                OpenError::Network(e.without_url())
            }
        })?;
        if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            return Ok(Hop::Answer(response));
        }
        let to = response.headers().get(LOCATION);
        to.and_then(|v| v.to_str().ok())
            .and_then(|v| at.join(v).ok())
            .map(Hop::To)
            .ok_or(OpenError::Link(LinkError::BadRedirect))
    }
}

/// Whether the resolver refused the address, somewhere in the causes of the error.
fn is_forbidden(error: &reqwest::Error) -> bool {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(e) = cause {
        if e.is::<Forbidden>() {
            return true;
        }
        cause = e.source();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_addresses() {
        for ok in [
            "1.1.1.1",
            "151.101.3.42",
            "100.63.0.1",
            "172.32.0.1",
            "192.0.1.1",
            "198.17.0.1",
            "2606:4700::1111",
            "2a04:4e42::810",
            "2001:4860:4860::8888",
            "::ffff:1.1.1.1",
            "64:ff9b::1.1.1.1",
        ] {
            assert!(is_public(ok.parse().unwrap()), "{ok}");
        }
        for bad in [
            "0.0.0.0",
            "0.1.2.3",
            "10.1.2.3",
            "100.64.0.1",
            "100.127.255.255",
            "127.0.0.1",
            "127.9.9.9",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "192.0.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "198.19.255.1",
            "203.0.113.5",
            "224.0.0.1",
            "239.1.1.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::10.0.0.1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.1.1",
            "64:ff9b::10.0.0.1",
            "64:ff9b::7f00:1",
            "64:ff9b:1::1.1.1.1",
            "fe80::1",
            "fec0::1",
            "fc00::1",
            "fd12:3456::1",
            "ff02::1",
            "2001::1",
            "2001:db8::1",
            "2002:7f00:1::",
            "3fff::1",
        ] {
            assert!(!is_public(bad.parse().unwrap()), "{bad}");
        }
    }

    #[test]
    fn pauses() {
        let pause = |text: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(RETRY_AFTER, text.parse().unwrap());
            retry_after(&headers)
        };
        assert_eq!((pause("0"), pause(" 90 ")), (Some(0), Some(90)));
        assert_eq!(pause("18446744073709551615"), Some(3600));
        assert_eq!(pause("99999999999999999999999"), Some(3600));
        for bad in ["", "-1", "+5", "1.5", "Wed, 21 Oct 2026 07:28:00 GMT"] {
            assert_eq!(pause(bad), None, "{bad}");
        }
        assert_eq!(retry_after(&HeaderMap::new()), None);
    }

    #[test]
    fn links() {
        let check = |raw: &str| check_link(&Url::parse(raw).unwrap(), Reach::Public);
        for ok in [
            "https://example.org/a.pdf",
            "http://example.org:8080/",
            "http://1.1.1.1/",
        ] {
            assert_eq!(check(ok), Ok(()), "{ok}");
        }
        for (bad, error) in [
            ("ftp://example.org/a.pdf", LinkError::NotWeb),
            ("file:///etc/passwd", LinkError::NotWeb),
            ("data:application/pdf,x", LinkError::NotWeb),
            ("https://u:p@example.org/", LinkError::Credentials),
            ("https://u@example.org/", LinkError::Credentials),
            ("https://scholar.google.com/x.pdf", LinkError::Scholar),
            ("http://127.0.0.1/", LinkError::Forbidden),
            // Other ways to write the same address.
            ("http://2130706433/", LinkError::Forbidden),
            ("http://0x7f.1/", LinkError::Forbidden),
            ("http://0177.0.0.1/", LinkError::Forbidden),
            ("http://[::1]/", LinkError::Forbidden),
            ("http://[::ffff:10.0.0.1]/", LinkError::Forbidden),
            ("http://192.168.1.1:8080/", LinkError::Forbidden),
        ] {
            assert_eq!(check(bad), Err(error), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_name_of_a_private_address_is_refused() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://localhost:{}/",
            listener.local_addr().unwrap().port()
        );
        let second = Duration::from_secs(1);
        let strict = Downloader::new(Reach::Public, false, second, second).unwrap();
        let url = Url::parse(&url).unwrap();
        let result = strict.get(&url, &url).await;
        assert!(
            matches!(result, Err(OpenError::Link(LinkError::Forbidden))),
            "{result:?}"
        );
        // Nobody connected.
        let accepted = tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
        assert!(accepted.is_err());
    }
}
