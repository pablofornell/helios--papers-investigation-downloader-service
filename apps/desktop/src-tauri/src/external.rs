//! Links that leave the app: a plain `http(s)` link goes to the system browser, nothing else does.
//!
//! PIDS shows links to arXiv, DOI, Scholar, publishers and links inside PDFs, so the host is
//! not limited. The scheme is: `file:`, `javascript:`, `data:`, custom schemes and addresses
//! with a user name or password never reach the system.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use url::Url;

/// At most one browser launch per this interval, so a page cannot spam the desktop.
const MIN_INTERVAL: Duration = Duration::from_secs(1);

/// Whether `url` may be handed to the system browser: `http` or `https`, with a host
/// and without user info.
pub fn is_external_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

/// Allows one event per [`MIN_INTERVAL`].
pub struct RateLimit {
    last: Mutex<Option<Instant>>,
}

impl RateLimit {
    pub const fn new() -> Self {
        Self {
            last: Mutex::new(None),
        }
    }

    /// True (and the slot is taken) when the last allowed event is old enough.
    pub fn allow(&self, now: Instant) -> bool {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        match *last {
            Some(prev) if now.saturating_duration_since(prev) < MIN_INTERVAL => false,
            _ => {
                *last = Some(now);
                true
            }
        }
    }
}

/// Opens `url` in the system browser if the rule and the rate limit allow it.
/// The launch runs on its own thread because the opener waits for the helper program.
/// Returns whether a launch was started.
pub fn open_in_browser(url: &Url, limit: &RateLimit) -> bool {
    if !is_external_web(url) || !limit.allow(Instant::now()) {
        return false;
    }
    // `Url::as_str` is the serialized form: it starts with `https:` and has no spaces.
    let target = url.as_str().to_owned();
    std::thread::spawn(move || {
        if let Err(e) = tauri_plugin_opener::open_url(&target, None::<&str>) {
            eprintln!("pids-desktop: could not open the browser: {e}");
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(s: &str) -> bool {
        is_external_web(&Url::parse(s).unwrap())
    }

    #[test]
    fn accepts_plain_web_links() {
        for s in [
            "https://arxiv.org/abs/1706.03762",
            "https://doi.org/10.5555/3295222.3295349",
            "https://scholar.google.com/scholar?q=attention&hl=en",
            "https://proceedings.neurips.cc/paper/2017/file/x.pdf#page=3",
            "http://example.org/paper.pdf",
            "https://example.org:8443/a",
            "https://192.168.1.20/x",
            "https://[::1]/x",
            "https://HuggingFace.CO/models",
        ] {
            assert!(web(s), "{s}");
        }
    }

    #[test]
    fn rejects_other_schemes() {
        for s in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "blob:https://example.org/3f6c1d1e",
            "ftp://example.org/x",
            "ws://example.org/",
            "mailto:a@example.org",
            "tauri://localhost/index.html",
            "ms-msdt:/id",
            "vscode://file/etc/passwd",
            "about:blank",
            "view-source:https://example.org/",
        ] {
            let ok = Url::parse(s).is_ok_and(|u| is_external_web(&u));
            assert!(!ok, "{s}");
        }
    }

    #[test]
    fn rejects_user_info() {
        for s in [
            "https://user@example.org/",
            "https://user:pw@example.org/",
            "https://:pw@example.org/",
            "http://example.org@evil.example/",
            "https://example.org:pw@evil.example/",
        ] {
            assert!(!web(s), "{s}");
        }
    }

    #[test]
    fn rate_limit_allows_one_per_interval() {
        let limit = RateLimit::new();
        let t0 = Instant::now();
        assert!(limit.allow(t0));
        assert!(!limit.allow(t0));
        assert!(!limit.allow(t0 + Duration::from_millis(999)));
        assert!(limit.allow(t0 + Duration::from_millis(1000)));
        assert!(!limit.allow(t0 + Duration::from_millis(1500)));
        assert!(limit.allow(t0 + Duration::from_millis(2000)));
    }

    #[test]
    fn denied_urls_do_not_use_the_rate_limit_slot() {
        let limit = RateLimit::new();
        assert!(!open_in_browser(
            &Url::parse("file:///etc/passwd").unwrap(),
            &limit
        ));
        assert!(limit.allow(Instant::now()));
    }
}
