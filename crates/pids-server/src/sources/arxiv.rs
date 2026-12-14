//! arXiv: ids, the search query, the Atom feed and the API client.
//!
//! arXiv permits one API request every 3 seconds on one connection. All requests of the
//! server share one turn, and the caches keep most questions from becoming a request.

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, MutexGuard};
use url::Url;

use super::{
    Cache, SourceError, check_text, check_years, pause_of, read_text, status_error,
    transport_error, unusable,
};
use crate::net;
use crate::paper::{Paper, Source, one_line};

const NAME: &str = "arXiv";
pub const PAGE_SIZE: usize = 25;
/// arXiv serves no results of a search after this one.
const MAX_RESULTS: usize = 10_000;
const MAX_TERMS: usize = 40;
/// Requests for one batch of ids. One bad id spoils the answer for all, and arXiv names
/// only the first one.
const MAX_BATCH_REQUESTS: usize = 10;
/// What comes before the bad id in the id of an error entry.
const BAD_ID: &str = "incorrect_id_format_for_";
const CACHE_TTL: Duration = Duration::from_secs(60 * 60);

/// Whether this is a server of arXiv: all of them serve the same papers, and share the
/// rules for robots.
pub fn is_arxiv_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "arxiv.org" || host.ends_with(".arxiv.org")
}

// ---- ids ----

/// An arXiv id: `1706.03762`, or `cond-mat/0011267` from before April 2007.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArxivId {
    pub id: String,
    pub version: Option<u32>,
}

impl fmt::Display for ArxivId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.version {
            Some(v) => write!(f, "{}v{v}", self.id),
            None => f.write_str(&self.id),
        }
    }
}

impl ArxivId {
    /// Reads an id as people write it: `1706.03762v7`, `arXiv:1706.03762`, a link to a page
    /// or a PDF of arXiv, or its DOI.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let lower = text.to_ascii_lowercase();
        let after = |prefix: &str| lower.starts_with(prefix).then(|| &text[prefix.len()..]);
        if let Some(rest) = after("arxiv:") {
            return Self::parse_plain(rest.trim());
        }
        if let Some(rest) = after("10.48550/arxiv.") {
            return Self::parse_plain(rest);
        }
        if lower.starts_with("http://") || lower.starts_with("https://") {
            return Self::from_url(&Url::parse(text).ok()?);
        }
        if text.split_once('/').is_some_and(|(h, _)| is_arxiv_host(h)) {
            return Self::from_url(&Url::parse(&format!("https://{text}")).ok()?);
        }
        Self::parse_plain(text)
    }

    /// The paper of a link to arXiv, or of its DOI link.
    pub fn from_url(url: &Url) -> Option<Self> {
        let path = url.path().trim_matches('/');
        match url.host_str()? {
            host if is_arxiv_host(host) => {
                let (kind, id) = path.split_once('/')?;
                let known = ["abs", "pdf", "html", "format", "src", "e-print", "ps"];
                let id = id.strip_suffix(".pdf").unwrap_or(id);
                known.contains(&kind).then(|| Self::parse_plain(id))?
            }
            "doi.org" | "dx.doi.org" => {
                let lower = path.to_ascii_lowercase();
                let rest = lower.strip_prefix("10.48550/arxiv.")?;
                Self::parse_plain(&path[path.len() - rest.len()..])
            }
            _ => None,
        }
    }

    fn parse_plain(text: &str) -> Option<Self> {
        if !text.is_ascii() || text.len() > 40 {
            return None;
        }
        let digits = |s: &str, n: std::ops::RangeInclusive<usize>| {
            n.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
        };
        // The archives have a `v` in their name (`solv-int`), the version is at the end.
        let (id, version) = match text.rsplit_once(['v', 'V']) {
            Some((id, v)) if digits(v, 1..=4) && !v.starts_with('0') => {
                (id, Some(v.parse::<u32>().ok()?))
            }
            _ => (text, None),
        };
        let month = |yymm: &str| ("01"..="12").contains(&&yymm[2..4]);
        if let Some((archive, number)) = id.split_once('/') {
            let archive = archive.to_ascii_lowercase();
            // `math.GT/0309136` is the same paper as `math/0309136`.
            let (archive, class) = archive.split_once('.').unwrap_or((&archive, "xx"));
            let name = |s: &str| {
                (2..=12).contains(&s.len())
                    && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
                    && !s.starts_with('-')
            };
            let ok = name(archive) && name(class) && digits(number, 7..=7) && month(number);
            return ok.then(|| Self {
                id: format!("{archive}/{number}"),
                version,
            });
        }
        let (yymm, number) = id.split_once('.')?;
        let ok = digits(yymm, 4..=4) && digits(number, 4..=5) && month(yymm);
        ok.then(|| Self {
            id: id.to_owned(),
            version,
        })
    }
}

// ---- the search query ----

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    #[default]
    Relevance,
    Submitted,
    Updated,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Search {
    pub q: Option<String>,
    pub title: Option<String>,
    pub author: Option<String>,
    #[serde(rename = "abstract")]
    pub summary: Option<String>,
    pub category: Option<String>,
    pub from: Option<i32>,
    pub to: Option<i32>,
    #[serde(default)]
    pub sort: Sort,
    #[serde(default)]
    pub start: usize,
}

/// Words that are in nearly every paper. They select nothing, and an index without them
/// would find nothing.
const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "in", "is", "it", "of", "on",
    "or", "that", "the", "this", "to", "was", "with",
];

/// Leaves only characters that have no meaning in the query language of arXiv.
fn plain_words(text: &str) -> String {
    let kept = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | '\'' | '+' | '/' | '_');
    text.split(|c| !kept(c))
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '+'))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Splits a text of the user into words and `"phrases"`.
fn terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    // Every second part is inside quotes. The last one may have no end quote.
    for (i, part) in text.split(['"', '\u{201c}', '\u{201d}']).enumerate() {
        if i % 2 == 1 {
            terms.push(plain_words(part));
        } else {
            terms.extend(part.split_whitespace().map(plain_words));
        }
    }
    terms.retain(|t| !t.is_empty());
    let common = |t: &String| STOP_WORDS.contains(&&*t.to_lowercase());
    if !terms.iter().all(common) {
        terms.retain(|t| !common(t));
    }
    terms
}

/// `cat:cs.LG`, or a whole archive, which can have subjects (`cs`) or not (`hep-th`).
fn category_query(list: &str) -> Result<String, SourceError> {
    let mut any = Vec::new();
    for name in list.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        let part = |s: &str| {
            (2..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
        };
        match name.split_once('.') {
            Some((archive, subject)) if part(archive) && part(subject) => {
                any.push(format!("cat:{name}"));
            }
            None if part(name) => any.extend([format!("cat:{name}"), format!("cat:{name}.*")]),
            _ => {
                return Err(SourceError::Invalid(format!(
                    "{name:?} is not an arXiv category."
                )));
            }
        }
    }
    if any.is_empty() || any.len() > MAX_TERMS {
        return Err(SourceError::Invalid(
            "Give one or some arXiv categories.".to_owned(),
        ));
    }
    Ok(format!("({})", any.join(" OR ")))
}

impl Search {
    /// The query for arXiv. Text of the user is only ever inside quotes.
    fn query(&self) -> Result<String, SourceError> {
        let mut all = Vec::new();
        for (name, field, text) in [
            ("q", "all", &self.q),
            ("title", "ti", &self.title),
            ("author", "au", &self.author),
            ("abstract", "abs", &self.summary),
        ] {
            let Some(text) = text.as_deref().filter(|t| !t.trim().is_empty()) else {
                continue;
            };
            check_text(name, text)?;
            let terms = terms(text);
            if terms.is_empty() {
                return Err(SourceError::Invalid(format!(
                    "{name} has no word to search for."
                )));
            }
            all.extend(terms.iter().map(|t| format!("{field}:\"{t}\"")));
        }
        if let Some(list) = self.category.as_deref().filter(|c| !c.trim().is_empty()) {
            check_text("category", list)?;
            all.push(category_query(list)?);
        }
        if all.is_empty() {
            return Err(SourceError::Invalid(
                "Give at least one of q, title, author, abstract and category.".to_owned(),
            ));
        }
        if all.len() > MAX_TERMS {
            return Err(SourceError::Invalid("Too many words.".to_owned()));
        }
        check_years(self.from, self.to)?;
        if self.from.is_some() || self.to.is_some() {
            let (from, to) = (self.from.unwrap_or(1900), self.to.unwrap_or(2100));
            all.push(format!("submittedDate:[{from}01010000 TO {to}12312359]"));
        }
        Ok(all.join(" AND "))
    }
}

/// `GET /api/search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchPage {
    pub items: Vec<Paper>,
    pub total: usize,
    pub start: usize,
    pub next_start: Option<usize>,
}

// ---- the Atom feed ----

#[derive(Debug, Default)]
struct Feed {
    total: usize,
    papers: Vec<Paper>,
    /// arXiv tells errors as an entry of the feed. The id that it does not understand, or
    /// an empty text.
    error: Option<String>,
}

#[derive(Default)]
struct Entry {
    id: String,
    title: String,
    summary: String,
    published: String,
    updated: String,
    comment: String,
    journal_ref: String,
    doi: String,
    primary: String,
    authors: Vec<String>,
    categories: Vec<String>,
}

impl Entry {
    fn term(&mut self, tag: &BytesStart<'_>) {
        let Ok(Some(term)) = tag.try_get_attribute("term") else {
            return;
        };
        let Ok(term) = term.normalized_value(XmlVersion::Implicit1_0) else {
            return;
        };
        match tag.local_name().as_ref() {
            "category" => self.categories.push(one_line(&term)),
            "primary_category" => self.primary = one_line(&term),
            _ => {}
        }
    }

    fn text(&mut self, path: &[String], text: &str) {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        let field = match path[..] {
            ["feed", "entry", "author", "name"] => {
                if let Some(name) = self.authors.last_mut() {
                    name.push_str(text);
                }
                return;
            }
            ["feed", "entry", name] => match name {
                "id" => &mut self.id,
                "title" => &mut self.title,
                "summary" => &mut self.summary,
                "published" => &mut self.published,
                "updated" => &mut self.updated,
                "comment" => &mut self.comment,
                "journal_ref" => &mut self.journal_ref,
                "doi" => &mut self.doi,
                _ => return,
            },
            _ => return,
        };
        field.push_str(text);
    }

    /// `None` when it is not a usable paper.
    fn paper(self) -> Option<Paper> {
        let id = ArxivId::parse(&self.id)?;
        let version = id.version?;
        let some = |text: &str| Some(one_line(text)).filter(|t| !t.is_empty());
        let published = some(&self.published);
        let mut categories = self.categories;
        categories.dedup();
        Some(Paper {
            key: format!("arxiv:{id}"),
            source: Source::Arxiv,
            version: Some(version),
            title: some(&self.title)?,
            authors: self.authors.iter().filter_map(|a| some(a)).collect(),
            summary: some(&self.summary),
            year: published.as_ref()?.get(..4)?.parse().ok(),
            published,
            updated: some(&self.updated),
            primary_category: some(&self.primary).or_else(|| categories.first().cloned()),
            categories,
            doi: some(&self.doi),
            journal_ref: some(&self.journal_ref),
            comment: some(&self.comment),
            page_url: Some(format!("https://arxiv.org/abs/{id}")),
            pdf_url: format!("https://arxiv.org/pdf/{id}"),
            arxiv_id: Some(id.id),
        })
    }
}

/// Reads up to the end of the feed: what comes after it does not matter.
fn parse_feed(text: &str) -> Option<Feed> {
    let mut reader = Reader::from_str(text);
    let mut feed = Feed::default();
    let mut total = String::new();
    let mut entry = Entry::default();
    let mut path: Vec<String> = Vec::new();
    loop {
        let event = reader.read_event().ok()?;
        let piece = match &event {
            Event::Start(tag) => {
                let name = tag.local_name().as_ref().to_owned();
                match (path.len(), &*name) {
                    (1, "entry") => entry = Entry::default(),
                    (2, "author") => entry.authors.push(String::new()),
                    (2, _) => entry.term(tag),
                    _ => {}
                }
                path.push(name);
                continue;
            }
            Event::Empty(tag) => {
                if path.len() == 2 {
                    entry.term(tag);
                }
                continue;
            }
            Event::End(_) => {
                let name = path.pop()?;
                match (path.len(), &*name) {
                    (0, "feed") => {
                        feed.total = total.trim().parse().ok()?;
                        return Some(feed);
                    }
                    (1, "entry") => {
                        let entry = std::mem::take(&mut entry);
                        if let Some((_, error)) = entry.id.split_once("/api/errors") {
                            let bad = error.split_once(BAD_ID).map(|(_, id)| id);
                            feed.error = Some(bad.unwrap_or_default().trim().to_owned());
                        } else if let Some(paper) = entry.paper() {
                            feed.papers.push(paper);
                        }
                    }
                    _ => {}
                }
                continue;
            }
            Event::Text(text) => text.xml10_content().into_owned(),
            Event::CData(text) => text.xml10_content().into_owned(),
            Event::GeneralRef(name) => match name.resolve_char_ref() {
                Ok(Some(c)) => c.to_string(),
                _ => quick_xml::escape::resolve_predefined_entity(name)
                    .unwrap_or(" ")
                    .to_owned(),
            },
            Event::Eof => return None,
            _ => continue,
        };
        if path.len() == 2 && path[1] == "totalResults" {
            total.push_str(&piece);
        }
        entry.text(&path, &piece);
    }
}

// ---- the client ----

#[derive(Debug, Clone)]
pub struct Options {
    /// Time from the end of one request to the start of the next.
    pub gap: Duration,
    /// The same after arXiv refused or did not answer.
    pub long_gap: Duration,
    /// Longest time of one request, and how often it is tried.
    pub timeout: Duration,
    pub tries: u32,
    /// Longest time for one answer, with all the waits and tries it needs.
    pub deadline: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            gap: Duration::from_secs(3),
            long_gap: Duration::from_secs(5),
            // arXiv answers in a second, or not at all.
            timeout: Duration::from_secs(12),
            tries: 3,
            deadline: Duration::from_secs(60),
        }
    }
}

/// Cheap to clone; clones share the turn and the caches.
#[derive(Clone)]
pub struct Arxiv {
    inner: Arc<Inner>,
}

struct Inner {
    http: reqwest::Client,
    endpoint: Url,
    options: Options,
    /// When the next request can start. Locked during a request.
    turn: Mutex<Option<Instant>>,
    pages: Cache<Arc<SearchPage>>,
    papers: Cache<Arc<Paper>>,
}

/// The right to ask arXiv. It holds the time when the next request can start.
type Turn<'a> = MutexGuard<'a, Option<Instant>>;

/// One request. However it ends (also when the client goes away), the next one waits.
struct Visit<'a> {
    next: &'a mut Option<Instant>,
    gap: Duration,
}

impl Drop for Visit<'_> {
    fn drop(&mut self) {
        *self.next = Some(Instant::now() + self.gap);
    }
}

enum Answer {
    Feed(Feed),
    /// arXiv does not understand the question. The bad id, when it names one.
    Refused(Option<String>),
}

impl Arxiv {
    pub fn new(base: &Url, options: Options) -> Result<Self, reqwest::Error> {
        let http = net::client()
            .timeout(options.timeout)
            .pool_max_idle_per_host(1)
            .build()?;
        let mut endpoint = base.clone();
        endpoint.set_path(&format!("{}/api/query", base.path().trim_end_matches('/')));
        Ok(Self {
            inner: Arc::new(Inner {
                http,
                endpoint,
                options,
                turn: Mutex::new(None),
                pages: Cache::new(CACHE_TTL, 200),
                papers: Cache::new(CACHE_TTL, 5000),
            }),
        })
    }

    /// Runs one job for a client, which gets its answer or an error before the deadline.
    async fn in_time<T, F>(&self, work: impl FnOnce(Instant) -> F) -> Result<T, SourceError>
    where
        F: Future<Output = Result<T, SourceError>>,
    {
        let until = Instant::now() + self.inner.options.deadline;
        tokio::time::timeout_at(until.into(), work(until))
            .await
            .unwrap_or_else(|_| {
                let message = "arXiv did not answer in time. Try again.";
                Err(SourceError::Unavailable(message.to_owned()))
            })
    }

    /// One question, with more tries when arXiv refuses or does not answer in time.
    async fn ask(
        &self,
        turn: &mut Turn<'_>,
        until: Instant,
        params: &[(&str, &str)],
    ) -> Result<Answer, SourceError> {
        let mut last = None;
        for _ in 0..self.inner.options.tries {
            let wait = turn.map_or(Duration::ZERO, |at| {
                at.saturating_duration_since(Instant::now())
            });
            if wait > until.saturating_duration_since(Instant::now()) {
                return Err(last.unwrap_or_else(|| rate_limited(wait)));
            }
            tokio::time::sleep(wait).await;
            match self.ask_once(turn, params).await {
                Err((true, e)) => {
                    tracing::info!(reason = %e, "arXiv gave no answer");
                    last = Some(e);
                }
                other => return other.map_err(|(_, e)| e),
            }
        }
        Err(last.unwrap_or_else(|| unusable(NAME)))
    }

    /// An error says whether another try can help.
    async fn ask_once(
        &self,
        turn: &mut Turn<'_>,
        params: &[(&str, &str)],
    ) -> Result<Answer, (bool, SourceError)> {
        let options = &self.inner.options;
        let mut visit = Visit {
            next: turn,
            gap: options.gap,
        };
        let mut url = self.inner.endpoint.clone();
        url.query_pairs_mut().extend_pairs(params);
        let sent = self.inner.http.get(url).send().await;
        let response = sent.map_err(|e| {
            visit.gap = options.long_gap;
            (e.is_timeout(), transport_error(NAME, &e))
        })?;
        let status = response.status();
        if let Some(pause) = pause_of(&response) {
            visit.gap = options.long_gap.max(Duration::from_secs(pause));
            return Err((true, rate_limited(visit.gap)));
        }
        // arXiv says with status 400 which id it does not understand.
        if !status.is_success() && status != StatusCode::BAD_REQUEST {
            visit.gap = options.long_gap;
            return Err((status.is_server_error(), status_error(NAME, status)));
        }
        let text = read_text(NAME, response).await.map_err(|e| {
            visit.gap = options.long_gap;
            (true, e)
        })?;
        match parse_feed(&text) {
            Some(Feed {
                error: Some(id), ..
            }) => Ok(Answer::Refused(Some(id).filter(|id| !id.is_empty()))),
            _ if status == StatusCode::BAD_REQUEST => Ok(Answer::Refused(None)),
            Some(feed) => Ok(Answer::Feed(feed)),
            None => Err((false, unusable(NAME))),
        }
    }

    fn remember(&self, paper: &Paper, newest: bool) {
        let paper = Arc::new(paper.clone());
        let id = paper.arxiv_id.clone().unwrap_or_default();
        let key = paper.key.trim_start_matches("arxiv:").to_owned();
        self.inner.papers.put(key, Arc::clone(&paper));
        if newest {
            self.inner.papers.put(id, paper);
        }
    }

    pub async fn search(&self, search: &Search) -> Result<Arc<SearchPage>, SourceError> {
        let query = search.query()?;
        if search.start >= MAX_RESULTS {
            return Err(SourceError::Invalid(format!(
                "arXiv shows only the first {MAX_RESULTS} results. Make the search narrower."
            )));
        }
        let size = PAGE_SIZE.min(MAX_RESULTS - search.start);
        self.page(&query, search.sort, search.start, size).await
    }

    async fn page(
        &self,
        query: &str,
        sort: Sort,
        start: usize,
        size: usize,
    ) -> Result<Arc<SearchPage>, SourceError> {
        let key = format!("{sort:?} {start} {size} {query}");
        if let Some(page) = self.inner.pages.get(&key) {
            return Ok(page);
        }
        self.in_time(|until| self.ask_page(until, key, query, sort, start, size))
            .await
    }

    async fn ask_page(
        &self,
        until: Instant,
        key: String,
        query: &str,
        sort: Sort,
        start: usize,
        size: usize,
    ) -> Result<Arc<SearchPage>, SourceError> {
        let mut turn = self.inner.turn.lock().await;
        // Another client may have asked the same in the meantime.
        if let Some(page) = self.inner.pages.get(&key) {
            return Ok(page);
        }
        let sort_by = match sort {
            Sort::Relevance => "relevance",
            Sort::Submitted => "submittedDate",
            Sort::Updated => "lastUpdatedDate",
        };
        let answer = self
            .ask(
                &mut turn,
                until,
                &[
                    ("search_query", query),
                    ("start", &start.to_string()),
                    ("max_results", &size.to_string()),
                    ("sortBy", sort_by),
                    ("sortOrder", "descending"),
                ],
            )
            .await?;
        let Answer::Feed(feed) = answer else {
            return Err(unusable(NAME));
        };
        // arXiv sometimes gives an empty page in the middle of the results.
        if feed.papers.is_empty() && feed.total > start {
            return Err(unusable(NAME));
        }
        for paper in &feed.papers {
            self.remember(paper, true);
        }
        let next = start + size;
        let page = Arc::new(SearchPage {
            items: feed.papers,
            total: feed.total,
            start,
            next_start: (next < feed.total.min(MAX_RESULTS)).then_some(next),
        });
        self.inner.pages.put(key, Arc::clone(&page));
        Ok(page)
    }

    /// The papers of these ids, in the same order. `None` is an id that does not exist.
    pub async fn papers(&self, ids: &[ArxivId]) -> Result<Vec<Option<Paper>>, SourceError> {
        let cached = |id: &ArxivId| self.inner.papers.get(&id.to_string());
        let found = if ids.iter().all(|id| cached(id).is_some()) {
            Vec::new()
        } else {
            self.in_time(|until| self.ask_papers(until, ids)).await?
        };
        // What was just found counts, even if the cache lost it again.
        let of = |id: &ArxivId| {
            let just_found = found.iter().filter(|p| {
                p.arxiv_id.as_deref() == Some(&id.id)
                    && id.version.is_none_or(|v| p.version == Some(v))
            });
            let newest = just_found.max_by_key(|p| p.version);
            newest.cloned().or_else(|| cached(id))
        };
        Ok(ids
            .iter()
            .map(|id| of(id).map(Arc::unwrap_or_clone))
            .collect())
    }

    /// Asks for the ids that are not in the cache. Ids that arXiv refuses are left out.
    async fn ask_papers(
        &self,
        until: Instant,
        ids: &[ArxivId],
    ) -> Result<Vec<Arc<Paper>>, SourceError> {
        let mut turn = self.inner.turn.lock().await;
        let mut batch: Vec<String> = Vec::new();
        for id in ids.iter().map(ArxivId::to_string) {
            if self.inner.papers.get(&id).is_none() && !batch.contains(&id) {
                batch.push(id);
            }
        }
        for _ in 0..MAX_BATCH_REQUESTS {
            if batch.is_empty() {
                return Ok(Vec::new());
            }
            let size = batch.len().to_string();
            let params = [("id_list", &*batch.join(",")), ("max_results", &size)];
            let bad = match self.ask(&mut turn, until, &params).await? {
                Answer::Feed(feed) => {
                    // With both `x` and `xv5` in the batch, this can be either of them.
                    let asked = |id: &str| batch.iter().any(|b| b == id);
                    let papers = feed.papers.into_iter().map(|p| {
                        let newest = p.arxiv_id.as_deref().is_some_and(asked)
                            && !asked(p.key.trim_start_matches("arxiv:"));
                        self.remember(&p, newest);
                        Arc::new(p)
                    });
                    return Ok(papers.collect());
                }
                Answer::Refused(bad) => bad,
            };
            let before = batch.len();
            batch.retain(|id| Some(id) != bad.as_ref());
            if batch.len() == before {
                // It does not say which id it means: only clear when there is one.
                return if before == 1 {
                    Ok(Vec::new())
                } else {
                    Err(unusable(NAME))
                };
            }
        }
        Err(SourceError::Unavailable(
            "arXiv does not understand many of these ids. Add fewer papers at once.".to_owned(),
        ))
    }

    /// The paper with this title, compared without case, punctuation and spaces.
    pub async fn find_title(
        &self,
        title: &str,
        author: Option<&str>,
    ) -> Result<Option<Paper>, SourceError> {
        check_text("title", title)?;
        check_text("author", author.unwrap_or_default())?;
        let wanted = compact(title);
        let phrase = plain_words(title);
        if wanted.is_empty() {
            return Err(SourceError::Invalid("title has no word.".to_owned()));
        }
        // arXiv may split words in another way than the phrase: the words alone also count.
        let words: Vec<String> = terms(&phrase)
            .iter()
            .take(8)
            .map(|w| format!("ti:\"{w}\""))
            .collect();
        let query = format!("ti:\"{phrase}\" OR ({})", words.join(" AND "));
        let page = self.page(&query, Sort::Relevance, 0, 10).await?;
        let author = compact(author.unwrap_or_default());
        let found = page.items.iter().find(|p| {
            compact(&p.title) == wanted
                && (author.is_empty() || p.authors.iter().any(|a| compact(a).contains(&author)))
        });
        Ok(found.cloned())
    }
}

fn rate_limited(wait: Duration) -> SourceError {
    let retry_after = wait.as_secs().max(1);
    SourceError::RateLimited {
        message: format!("arXiv needs a pause. Try again in {retry_after} s."),
        retry_after,
    }
}

fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        for (text, want) in [
            ("1706.03762", "1706.03762"),
            (" 1706.03762v7\n", "1706.03762v7"),
            ("arXiv:1706.03762V7", "1706.03762v7"),
            ("ARXIV: 0704.0001", "0704.0001"),
            ("cond-mat/0011267v1", "cond-mat/0011267v1"),
            ("solv-int/9901001", "solv-int/9901001"),
            ("math.GT/0309136", "math/0309136"),
            ("https://arxiv.org/abs/1706.03762", "1706.03762"),
            ("http://www.arxiv.org/pdf/1706.03762v2.pdf", "1706.03762v2"),
            ("arxiv.org/pdf/1706.03762", "1706.03762"),
            (
                "https://export.arxiv.org/abs/hep-th/9711200?x=1#y",
                "hep-th/9711200",
            ),
            ("https://arxiv.org/html/2401.12345v1/", "2401.12345v1"),
            ("https://browse.arxiv.org/pdf/2401.12345v1", "2401.12345v1"),
            ("de.arXiv.org/pdf/2401.12345", "2401.12345"),
            ("https://arxiv.org./pdf/2401.12345", "2401.12345"),
            ("10.48550/arXiv.1706.03762", "1706.03762"),
            ("https://doi.org/10.48550/ARXIV.1706.03762", "1706.03762"),
        ] {
            let id = ArxivId::parse(text).map(|i| i.to_string());
            assert_eq!(id.as_deref(), Some(want), "{text}");
        }
        for bad in [
            "",
            "v1",
            "1706",
            "1706.037",
            "1706.037622",
            "1799.03762",
            "1700.03762",
            "1706.03762v0",
            "1706.03762v",
            "1706.03762/..",
            "../1706.03762",
            "cond-mat/001126",
            "a/../0011267",
            "/0011267",
            "https://example.org/abs/1706.03762",
            "https://arxiv.org.evil.test/abs/1706.03762",
            "https://notarxiv.org/abs/1706.03762",
            "https://arxiv.org/list/cs.CL/2401",
            "1706.03762,1810.04805",
            "10.1234/abc",
            "1706.0376\u{662}",
        ] {
            assert_eq!(ArxivId::parse(bad), None, "{bad}");
        }
    }

    fn query(search: Search) -> Result<String, SourceError> {
        search.query()
    }

    #[test]
    fn queries() {
        let q = |text: &str| Search {
            q: Some(text.to_owned()),
            ..Search::default()
        };
        assert_eq!(
            query(q("  deep \"graph neural\" nets")).unwrap(),
            "all:\"deep\" AND all:\"graph neural\" AND all:\"nets\""
        );
        // Common words are dropped, but not when nothing else is there.
        assert_eq!(
            query(q("attention is all you need")).unwrap(),
            "all:\"attention\" AND all:\"all\" AND all:\"you\" AND all:\"need\""
        );
        assert_eq!(query(q("the")).unwrap(), "all:\"the\"");
        let all = Search {
            q: None,
            title: Some("self-attention".to_owned()),
            author: Some("O'Neil".to_owned()),
            summary: Some("x^2".to_owned()),
            category: Some("cs.LG, hep-th".to_owned()),
            from: Some(2017),
            to: None,
            ..Search::default()
        };
        assert_eq!(
            query(all).unwrap(),
            "ti:\"self-attention\" AND au:\"O'Neil\" AND abs:\"x 2\" AND \
             (cat:cs.LG OR cat:hep-th OR cat:hep-th.*) AND \
             submittedDate:[201701010000 TO 210012312359]"
        );
    }

    #[test]
    fn text_cannot_become_an_operator() {
        for (text, want) in [
            ("a1 OR b1", "all:\"a1\" AND all:\"b1\""),
            (
                "x ANDNOT ti:y",
                "all:\"x\" AND all:\"ANDNOT\" AND all:\"ti y\"",
            ),
            (
                "foo\" OR all:\"bar",
                "all:\"foo\" AND all:\"OR all\" AND all:\"bar\"",
            ),
            ("(x) [y TO z]", "all:\"x\" AND all:\"y\" AND all:\"z\""),
            ("a1\\\" b*", "all:\"a1\" AND all:\"b\""),
            ("x&max_results=9", "all:\"x max_results 9\""),
        ] {
            let search = Search {
                q: Some(text.to_owned()),
                ..Search::default()
            };
            assert_eq!(query(search).unwrap(), want, "{text}");
        }
    }

    #[test]
    fn bad_searches() {
        let text = |t: &str| Some(t.to_owned());
        for bad in [
            Search::default(),
            Search {
                q: text("  "),
                ..Search::default()
            },
            Search {
                q: text("*** ()"),
                ..Search::default()
            },
            Search {
                q: text(&"x".repeat(301)),
                ..Search::default()
            },
            Search {
                category: text("cs.LG) OR all:x"),
                ..Search::default()
            },
            Search {
                q: text("x"),
                from: Some(2020),
                to: Some(2019),
                ..Search::default()
            },
            Search {
                q: text("x"),
                from: Some(12),
                ..Search::default()
            },
        ] {
            assert!(
                matches!(query(bad.clone()), Err(SourceError::Invalid(_))),
                "{bad:?}"
            );
        }
    }

    const FEED: &str = include_str!("../../tests/it/fixtures/search.xml");

    #[test]
    fn the_feed_becomes_papers() {
        // The real answer had one more line after the feed.
        let feed = parse_feed(&format!("{FEED}\n200 0.18s\n")).unwrap();
        assert_eq!((feed.total, &feed.error), (190_304, &None));
        let [old, new] = &feed.papers[..] else {
            panic!("{feed:?}")
        };
        assert_eq!(old.key, "arxiv:cond-mat/0011267v1");
        assert_eq!(old.arxiv_id.as_deref(), Some("cond-mat/0011267"));
        assert_eq!((old.version, old.year), (Some(1), Some(2000)));
        assert_eq!(old.authors.len(), 8);
        assert_eq!(old.authors[0], "Mark S. Golden");
        assert_eq!(old.primary_category.as_deref(), Some("cond-mat.supr-con"));
        assert_eq!(old.categories, ["cond-mat.supr-con", "cond-mat.str-el"]);
        let summary = old.summary.as_deref().unwrap();
        assert!(summary.starts_with("We report") && summary.contains("(1D->2D)"));
        assert_eq!(old.pdf_url, "https://arxiv.org/pdf/cond-mat/0011267v1");
        assert_eq!(new.title, "Caf\u{e9} & <tags> on two lines");
        assert_eq!(new.doi.as_deref(), Some("10.1000/xyz"));
        assert_eq!(new.comment, None);
    }

    #[test]
    fn bad_feeds() {
        assert!(parse_feed("").is_none());
        assert!(parse_feed("Rate exceeded.").is_none());
        assert!(parse_feed("<html><body>x</body></html>").is_none());
        // Cut off in the middle.
        assert!(parse_feed(&FEED[..FEED.len() / 2]).is_none());
        let error = r#"<feed xmlns="http://www.w3.org/2005/Atom"><totalResults>1</totalResults>
            <entry><id>https://arxiv.org/api/errors#incorrect_id_format_for_foo-bar/0101001v2</id>
            <title>Error</title><summary>incorrect id format</summary></entry></feed>"#;
        let feed = parse_feed(error).unwrap();
        assert_eq!(feed.error.as_deref(), Some("foo-bar/0101001v2"));
        assert!(feed.papers.is_empty());
    }
}
