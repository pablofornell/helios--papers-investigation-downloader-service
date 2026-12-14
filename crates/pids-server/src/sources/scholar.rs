//! Google Scholar through SerpApi, with the key of the user.
//!
//! PIDS never requests a page of Scholar itself: its `robots.txt` forbids that. The key
//! is in the query of every request, because SerpApi wants it there. So no URL and no
//! text of an answer of SerpApi may reach a log, an error or the client unchecked.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use reqwest::Response;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use super::arxiv::ArxivId;
use super::{
    Cache, SourceError, check_text, check_years, read_text, status_error, transport_error, unusable,
};
use crate::config::Secret;
use crate::net;
use crate::paper::{one_line, web_url};

const NAME: &str = "SerpApi";
const PAGE_SIZE: usize = 10;
const CACHE_TTL: Duration = Duration::from_secs(60 * 60);
const DEFAULT_RETRY_AFTER: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeySource {
    Ui,
    Env,
}

#[derive(Clone)]
struct Access {
    key: Secret,
    source: KeySource,
    searches_left: Option<u64>,
}

/// What the settings show of the key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyInfo {
    pub source: Option<KeySource>,
    pub searches_left: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Search {
    pub q: String,
    pub from: Option<i32>,
    pub to: Option<i32>,
    #[serde(default)]
    pub start: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub title: String,
    pub authors: Vec<String>,
    pub summary: String,
    pub snippet: String,
    pub year: Option<i32>,
    pub cited_by: Option<u64>,
    pub cited_by_url: Option<String>,
    pub page_url: Option<String>,
    pub pdf_url: Option<String>,
    pub arxiv_id: Option<String>,
}

/// `GET /api/scholar`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchPage {
    pub items: Vec<Hit>,
    pub total: Option<u64>,
    pub start: usize,
    pub next_start: Option<usize>,
}

/// Cheap to clone; clones share the key and the cache.
#[derive(Clone)]
pub struct Scholar {
    inner: Arc<Inner>,
}

struct Inner {
    http: reqwest::Client,
    base: Url,
    access: Mutex<Option<Access>>,
    pages: Cache<Arc<SearchPage>>,
    /// One search at a time, so that the same question twice costs one search.
    turn: Arc<tokio::sync::Mutex<()>>,
}

impl Scholar {
    pub fn new(base: &Url, timeout: Duration) -> Result<Self, reqwest::Error> {
        Ok(Self {
            inner: Arc::new(Inner {
                http: net::client().timeout(timeout).build()?,
                base: base.clone(),
                access: Mutex::default(),
                pages: Cache::new(CACHE_TTL, 200),
                turn: Arc::default(),
            }),
        })
    }

    fn access(&self) -> std::sync::MutexGuard<'_, Option<Access>> {
        let access = &self.inner.access;
        access.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_key(&self, key: Option<(Secret, KeySource)>, searches_left: Option<u64>) {
        *self.access() = key.map(|(key, source)| Access {
            key,
            source,
            searches_left,
        });
    }

    pub fn key_info(&self) -> KeyInfo {
        self.access()
            .as_ref()
            .map_or_else(KeyInfo::default, |a| KeyInfo {
                source: Some(a.source),
                searches_left: a.searches_left,
            })
    }

    async fn get(
        &self,
        path: &str,
        params: &[(&str, &str)],
        key: &Secret,
    ) -> Result<Value, SourceError> {
        let mut url = self.inner.base.clone();
        url.set_path(&format!("{}/{path}", url.path().trim_end_matches('/')));
        url.query_pairs_mut()
            .extend_pairs(params)
            .append_pair("api_key", key.expose());
        let sent = self.inner.http.get(url).send().await;
        let response = sent.map_err(|e| transport_error(NAME, &e))?;
        check_status(&response)?;
        let text = read_text(NAME, response).await?;
        serde_json::from_str(&text).map_err(|_| unusable(NAME))
    }

    /// Asks SerpApi about the account of a key: the searches that are left, when it says so.
    /// This costs no search.
    pub async fn check_key(&self, key: &Secret) -> Result<Option<u64>, SourceError> {
        let account = self.get("account.json", &[], key).await?;
        if account.get("error").is_some() {
            return Err(SourceError::KeyRefused);
        }
        Ok(account["total_searches_left"]
            .as_u64()
            .or_else(|| account["plan_searches_left"].as_u64()))
    }

    /// `None` when there is no key.
    pub async fn search(&self, search: &Search) -> Result<Option<Arc<SearchPage>>, SourceError> {
        let q = one_line(&search.q);
        if q.is_empty() {
            return Err(SourceError::Invalid("q is empty.".to_owned()));
        }
        check_text("q", &q)?;
        check_years(search.from, search.to)?;
        if search.start > 1000 {
            return Err(SourceError::Invalid(
                "Google Scholar shows only the first 1000 results.".to_owned(),
            ));
        }
        let year = |y: Option<i32>| y.map(|y| y.to_string()).unwrap_or_default();
        let (from, to, start) = (year(search.from), year(search.to), search.start.to_string());
        let cache_key = format!("{from} {to} {start} {q}");
        // A client that leaves before its turn costs nothing.
        let turn = Arc::clone(&self.inner.turn).lock_owned().await;
        let Some(Access { key, .. }) = self.access().clone() else {
            return Ok(None);
        };
        if let Some(page) = self.inner.pages.get(&cache_key) {
            return Ok(Some(page));
        }
        let me = self.clone();
        let first = search.start;
        // On its own task: from here on the search costs, so its answer goes to the cache
        // even when the client does not wait for it.
        let paid = tokio::spawn(async move {
            let _turn = turn;
            let num = PAGE_SIZE.to_string();
            let mut params = vec![
                ("engine", "google_scholar"),
                ("hl", "en"),
                ("q", &*q),
                ("start", &*start),
                ("num", &*num),
            ];
            params.extend([("as_ylo", &*from), ("as_yhi", &*to)]);
            params.retain(|(_, value)| !value.is_empty());
            let answer = me.get("search.json", &params, &key).await?;
            let page = Arc::new(read_page(&answer, first)?);
            me.inner.pages.put(cache_key, Arc::clone(&page));
            me.count_search(&key).await;
            Ok(page)
        });
        // It fails only after a crash, whose text is in the log.
        paid.await.map_err(|_| unusable(NAME))?.map(Some)
    }

    /// Keeps the number of searches that are left.
    async fn count_search(&self, key: &Secret) {
        let update = |count: &dyn Fn(Option<u64>) -> Option<u64>| {
            let mut access = self.access();
            // Another key may be there now.
            if let Some(a) = access.as_mut().filter(|a| a.key.expose() == key.expose()) {
                a.searches_left = count(a.searches_left);
                return a.searches_left;
            }
            Some(0)
        };
        if update(&|left| left.map(|n| n.saturating_sub(1))).is_none()
            && let Ok(Ok(left)) =
                tokio::time::timeout(Duration::from_secs(5), self.check_key(key)).await
        {
            update(&|_| left);
        }
    }
}

fn check_status(response: &Response) -> Result<(), SourceError> {
    match response.status() {
        s if s.is_success() => Ok(()),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(SourceError::KeyRefused),
        StatusCode::TOO_MANY_REQUESTS => Err(SourceError::RateLimited {
            message:
                "SerpApi refuses more searches: the plan has none left, or they came too fast."
                    .to_owned(),
            retry_after: net::retry_after(response.headers()).unwrap_or(DEFAULT_RETRY_AFTER),
        }),
        s => Err(status_error(NAME, s)),
    }
}

fn read_page(answer: &Value, start: usize) -> Result<SearchPage, SourceError> {
    let results = answer["organic_results"].as_array();
    // "No results" is also told as an error.
    let nothing = answer["error"]
        .as_str()
        .is_some_and(|e| e.contains("returned any results"));
    if results.is_none() && !nothing && answer["search_information"].is_null() {
        return Err(unusable(NAME));
    }
    let items = results.into_iter().flatten().filter_map(read_hit).collect();
    let more = ["serpapi_pagination", "pagination"]
        .iter()
        .any(|p| answer[p]["next"].is_string());
    Ok(SearchPage {
        items,
        total: answer["search_information"]["total_results"].as_u64(),
        start,
        next_start: more.then_some(start + PAGE_SIZE),
    })
}

fn read_hit(hit: &Value) -> Option<Hit> {
    let text = |v: &Value| one_line(v.as_str().unwrap_or_default());
    let link = |v: &Value| v.as_str().and_then(web_url);
    let title = Some(text(&hit["title"])).filter(|t| !t.is_empty())?;
    let summary = text(&hit["publication_info"]["summary"]);
    let (authors, year) = read_summary(&summary);
    let page = link(&hit["link"]);
    let resources = hit["resources"].as_array().into_iter().flatten();
    let files: Vec<(bool, Url)> = resources
        .filter_map(|r| {
            let pdf = text(&r["file_format"]).eq_ignore_ascii_case("pdf");
            Some((pdf, link(&r["link"])?))
        })
        .collect();
    let links = files.iter().map(|(_, url)| url).chain(&page);
    let arxiv_id = links.clone().find_map(ArxivId::from_url);
    let pdf = files.iter().find(|(pdf, _)| *pdf).map(|(_, url)| url);
    let pdf = pdf.or_else(|| links.clone().find(|url| super::import::is_pdf_link(url)));
    let cited = &hit["inline_links"]["cited_by"];
    Some(Hit {
        title,
        authors,
        snippet: text(&hit["snippet"]),
        year,
        cited_by: cited["total"].as_u64(),
        cited_by_url: link(&cited["link"]).map(String::from),
        pdf_url: pdf.map(Url::to_string),
        page_url: page.as_ref().map(Url::to_string),
        arxiv_id: arxiv_id.map(|id| id.to_string()),
        summary,
    })
}

/// Authors and year from `A Vaswani, N Shazeer… - Advances in neural…, 2017 - nips.cc`.
fn read_summary(summary: &str) -> (Vec<String>, Option<i32>) {
    let mut parts = summary.split(" - ");
    let authors = parts.next().unwrap_or_default();
    let authors = authors
        .split(',')
        .map(|a| a.trim().trim_end_matches(['…', '.']).trim())
        .filter(|a| !a.is_empty())
        .map(str::to_owned)
        .collect();
    let year = parts.next().and_then(|place| {
        let last = place.rsplit([',', ' ']).next()?;
        let year = last.parse().ok().filter(|y| (1500..=2100).contains(y))?;
        (last.len() == 4).then_some(year)
    });
    (authors, year)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn summaries() {
        let read = |s: &str| {
            let (authors, year) = read_summary(s);
            (authors.join("|"), year)
        };
        assert_eq!(
            read(
                "A Vaswani, N Shazeer, N Parmar… - Advances in neural …, 2017 - proceedings.neurips.cc"
            ),
            ("A Vaswani|N Shazeer|N Parmar".to_owned(), Some(2017))
        );
        assert_eq!(
            read("J Doe - 2020 - books.google.com"),
            ("J Doe".to_owned(), Some(2020))
        );
        assert_eq!(read("J Doe - example.org"), ("J Doe".to_owned(), None));
        assert_eq!(read(""), (String::new(), None));
    }

    #[test]
    fn hits() {
        let hit = read_hit(&json!({
            "title": "A  title",
            "link": "https://example.org/page",
            "snippet": "text",
            "publication_info": {"summary": "J Doe - Journal, 2001 - example.org"},
            "resources": [
                {"title": "x", "file_format": "HTML", "link": "https://example.org/x.html"},
                {"title": "arxiv.org", "file_format": "PDF", "link": "https://arxiv.org/pdf/1706.03762"}
            ],
            "inline_links": {"cited_by": {"total": 5, "link": "https://scholar.google.com/scholar?cites=1"}}
        }))
        .unwrap();
        assert_eq!(hit.title, "A title");
        assert_eq!(hit.arxiv_id.as_deref(), Some("1706.03762"));
        assert_eq!(
            hit.pdf_url.as_deref(),
            Some("https://arxiv.org/pdf/1706.03762")
        );
        assert_eq!((hit.year, hit.cited_by), (Some(2001), Some(5)));
        // Links that a page must not show.
        let hit = read_hit(&json!({"title": "x", "link": "javascript:alert(1)"})).unwrap();
        assert_eq!(
            (hit.page_url, hit.pdf_url, hit.cited_by),
            (None, None, None)
        );
        assert!(read_hit(&json!({"link": "https://example.org"})).is_none());
    }
}
