//! Process configuration, read once from the environment at startup.

use std::fmt;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use url::Url;

use crate::sources::arxiv::is_arxiv_host;

const DEFAULT_BIND: &str = "127.0.0.1:8760";
const DEFAULT_DATA_DIR: &str = "./data";
const DEFAULT_ALLOWED_ROOTS: &str = "/mnt";
const DEFAULT_ARXIV_API_BASE: &str = "https://export.arxiv.org";
const DEFAULT_ARXIV_BASE: &str = "https://arxiv.org";
const DEFAULT_SERPAPI_BASE: &str = "https://serpapi.com";
/// The `Crawl-delay` in the `robots.txt` of arXiv.
const DEFAULT_ARXIV_DELAY_SECS: u64 = 15;
const MIN_ARXIV_DELAY_SECS: u64 = 3;
const MAX_ARXIV_DELAY_SECS: u64 = 3600;

/// A secret string. `Debug` never prints the value.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The raw value. Call only where the secret is actually used.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([redacted])")
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub password: Secret,
    pub data_dir: PathBuf,
    pub allowed_roots: Vec<PathBuf>,
    pub serpapi_key: Option<Secret>,
    /// Pause between two arXiv PDFs.
    pub arxiv_delay: Duration,
    pub arxiv_api_base: Url,
    pub arxiv_base: Url,
    /// `arxiv_base` is not arXiv itself: it is trusted, wherever it is.
    pub arxiv_base_custom: bool,
    pub serpapi_base: Url,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("PIDS_PASSWORD must be set to a non-empty value")]
    MissingPassword,
    #[error("{var} is invalid: {reason}")]
    Invalid { var: &'static str, reason: String },
}

fn invalid(var: &'static str, reason: impl Into<String>) -> ConfigError {
    ConfigError::Invalid {
        var,
        reason: reason.into(),
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Builds the configuration from any variable source (tests pass a map).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        // An empty value (as Compose files give) counts as not set.
        let get = |name: &str| get(name).filter(|v| !v.trim().is_empty());
        let password = get("PIDS_PASSWORD").ok_or(ConfigError::MissingPassword)?;

        let bind_raw = get("PIDS_BIND").unwrap_or_else(|| DEFAULT_BIND.to_owned());
        let bind = bind_raw
            .parse::<SocketAddr>()
            .map_err(|e| invalid("PIDS_BIND", format!("{bind_raw:?}: {e}")))?;

        let data_dir = get("PIDS_DATA_DIR")
            .unwrap_or_else(|| DEFAULT_DATA_DIR.to_owned())
            .into();

        let roots_raw =
            get("PIDS_ALLOWED_ROOTS").unwrap_or_else(|| DEFAULT_ALLOWED_ROOTS.to_owned());
        let allowed_roots = parse_roots(&roots_raw)?;

        let serpapi_key = match get("PIDS_SERPAPI_KEY") {
            None => None,
            Some(raw) => Some(crate::key::parse_key(&raw).ok_or_else(|| {
                // Never the value.
                invalid("PIDS_SERPAPI_KEY", "it has characters that no key has")
            })?),
        };

        let base =
            |var, default: &str| parse_base(var, &get(var).unwrap_or_else(|| default.to_owned()));
        let arxiv_api_base = base("PIDS_ARXIV_API_BASE", DEFAULT_ARXIV_API_BASE)?;
        let arxiv_base = base("PIDS_ARXIV_BASE", DEFAULT_ARXIV_BASE)?;
        let serpapi_base = base("PIDS_SERPAPI_BASE", DEFAULT_SERPAPI_BASE)?;
        let arxiv_base_custom = arxiv_base.host_str().is_none_or(|h| !is_arxiv_host(h));

        let delay = match get("PIDS_ARXIV_DELAY_SECS") {
            None => DEFAULT_ARXIV_DELAY_SECS,
            Some(raw) => raw
                .trim()
                .parse::<u64>()
                .map_err(|e| invalid("PIDS_ARXIV_DELAY_SECS", format!("{raw:?}: {e}")))?,
        };
        let smallest = if arxiv_base_custom {
            0
        } else {
            MIN_ARXIV_DELAY_SECS
        };
        if !(smallest..=MAX_ARXIV_DELAY_SECS).contains(&delay) {
            return Err(invalid(
                "PIDS_ARXIV_DELAY_SECS",
                format!("must be between {smallest} and {MAX_ARXIV_DELAY_SECS}"),
            ));
        }

        Ok(Self {
            bind,
            password: Secret::new(password),
            data_dir,
            allowed_roots,
            serpapi_key,
            arxiv_delay: Duration::from_secs(delay),
            arxiv_api_base,
            arxiv_base,
            arxiv_base_custom,
            serpapi_base,
        })
    }
}

fn parse_roots(raw: &str) -> Result<Vec<PathBuf>, ConfigError> {
    let mut roots = Vec::new();
    for part in raw.split(':').filter(|p| !p.is_empty()) {
        let path = Path::new(part);
        if !path.is_absolute() {
            return Err(invalid(
                "PIDS_ALLOWED_ROOTS",
                format!("{part:?} is not absolute"),
            ));
        }
        if path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(invalid(
                "PIDS_ALLOWED_ROOTS",
                format!("{part:?} contains \"..\""),
            ));
        }
        // Rebuilding from components drops trailing slashes and "." segments.
        let root: PathBuf = path.components().collect();
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    if roots.is_empty() {
        return Err(invalid("PIDS_ALLOWED_ROOTS", "no path given"));
    }
    Ok(roots)
}

fn parse_base(var: &'static str, raw: &str) -> Result<Url, ConfigError> {
    let url = Url::parse(raw).map_err(|e| invalid(var, format!("not a URL: {e}")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(invalid(var, "must be an http(s) URL with a host"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(invalid(var, "must not have a query or fragment"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(var, "must not contain credentials"));
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_lookup(|k| map.get(k).cloned())
    }

    const PW: (&str, &str) = ("PIDS_PASSWORD", "pw");

    #[test]
    fn defaults() {
        let c = load(&[PW, ("PIDS_SERPAPI_KEY", "")]).unwrap();
        assert_eq!(c.bind, "127.0.0.1:8760".parse().unwrap());
        assert_eq!(c.data_dir, PathBuf::from("./data"));
        assert_eq!(c.allowed_roots, vec![PathBuf::from("/mnt")]);
        assert!(c.serpapi_key.is_none());
        assert_eq!(c.arxiv_delay, Duration::from_secs(15));
        assert_eq!(c.arxiv_api_base.as_str(), "https://export.arxiv.org/");
        assert_eq!(c.arxiv_base.as_str(), "https://arxiv.org/");
        assert!(!c.arxiv_base_custom);
        assert_eq!(c.serpapi_base.as_str(), "https://serpapi.com/");
    }

    #[test]
    fn password_is_required_and_non_empty() {
        for vars in [
            &[][..],
            &[("PIDS_PASSWORD", "")],
            &[("PIDS_PASSWORD", "  ")],
        ] {
            assert!(matches!(load(vars), Err(ConfigError::MissingPassword)));
        }
    }

    #[test]
    fn the_delay_is_zero_only_for_another_server() {
        let delay = |d| ("PIDS_ARXIV_DELAY_SECS", d);
        assert!(load(&[PW, delay("3")]).is_ok());
        for bad in ["0", "2", "-1", "x", "99999"] {
            assert!(load(&[PW, delay(bad)]).is_err(), "{bad}");
        }
        for arxiv in ["https://export.arxiv.org", "http://arxiv.org:80"] {
            assert!(load(&[PW, delay("0"), ("PIDS_ARXIV_BASE", arxiv)]).is_err());
        }
        let c = load(&[PW, delay("0"), ("PIDS_ARXIV_BASE", "http://127.0.0.1:9")]).unwrap();
        assert!(c.arxiv_base_custom && c.arxiv_delay.is_zero());
    }

    #[test]
    fn overrides_and_roots() {
        let c = load(&[
            PW,
            ("PIDS_BIND", "0.0.0.0:9000"),
            ("PIDS_DATA_DIR", "/var/lib/pids"),
            ("PIDS_ALLOWED_ROOTS", "/mnt/a/:/srv/papers::/mnt/a"),
            ("PIDS_SERPAPI_KEY", " abc123 "),
        ])
        .unwrap();
        assert_eq!(c.bind.port(), 9000);
        assert_eq!(c.data_dir, PathBuf::from("/var/lib/pids"));
        assert_eq!(
            c.allowed_roots,
            vec![PathBuf::from("/mnt/a"), PathBuf::from("/srv/papers")]
        );
        assert_eq!(c.serpapi_key.unwrap().expose(), "abc123");
    }

    #[test]
    fn invalid_values_are_rejected() {
        for (var, value) in [
            ("PIDS_BIND", "nope"),
            ("PIDS_ALLOWED_ROOTS", "relative/dir"),
            ("PIDS_ALLOWED_ROOTS", "/mnt/../etc"),
            ("PIDS_ALLOWED_ROOTS", ":"),
            ("PIDS_ARXIV_BASE", "ftp://x"),
            ("PIDS_ARXIV_API_BASE", "https://u:p@x"),
            ("PIDS_SERPAPI_BASE", "https://x/?a=b"),
        ] {
            assert!(load(&[PW, (var, value)]).is_err(), "{var}={value}");
        }
    }

    #[test]
    fn secrets_are_not_shown() {
        let vars = [("PIDS_PASSWORD", "hunter2"), ("PIDS_SERPAPI_KEY", "abcdef")];
        let dump = format!("{:?}", load(&vars).unwrap());
        assert!(!dump.contains("hunter2") && !dump.contains("abcdef"));
        assert!(dump.contains("redacted"));
        let error = load(&[PW, ("PIDS_SERPAPI_KEY", "se cret")]).unwrap_err();
        assert!(!error.to_string().contains("cret"));
    }
}
