//! Handlers of the sources, jobs, settings and storage routes. They only translate
//! between HTTP and the parts that do the work.

use std::fs::File;

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::api::{ApiError, ApiJson, ApiPath, ApiQuery, AppState, ErrorCode, VERSION};
use crate::paper::{Paper, one_line, valid_year, web_url};
use crate::queue::{Job, Queue, QueueStatus, StorageStatus, no_folder};
use crate::sources::arxiv::{self, ArxivId};
use crate::sources::import::{self, Import};
use crate::sources::scholar::{self, KeySource};
use crate::storage::{Storage, StorageError, StorageTest};

// ---- sources ----

pub async fn search(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<arxiv::Search>,
) -> Result<Response, ApiError> {
    let page = state.arxiv.search(&query).await?;
    Ok(Json(&*page).into_response())
}

#[derive(Deserialize)]
pub struct PaperQuery {
    id: String,
}

pub async fn paper(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<PaperQuery>,
) -> Result<Json<Paper>, ApiError> {
    let id = ArxivId::parse(&query.id)
        .ok_or_else(|| ApiError::invalid("This is not an arXiv id, such as 1706.03762v7."))?;
    let found = state.arxiv.papers(&[id]).await?.pop().flatten();
    found.map(Json).ok_or_else(|| {
        ApiError::new(
            ErrorCode::PaperNotFound,
            "arXiv does not know this paper or this version of it.",
        )
    })
}

#[derive(Deserialize)]
pub struct MatchQuery {
    title: String,
    author: Option<String>,
}

#[derive(Serialize)]
pub struct Match {
    paper: Option<Paper>,
}

pub async fn match_title(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<MatchQuery>,
) -> Result<Json<Match>, ApiError> {
    let found = state
        .arxiv
        .find_title(&query.title, query.author.as_deref());
    Ok(Json(Match {
        paper: found.await?,
    }))
}

pub async fn scholar(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<scholar::Search>,
) -> Result<Response, ApiError> {
    let page = state.scholar.search(&query).await?.ok_or_else(|| {
        ApiError::new(
            ErrorCode::ScholarKeyMissing,
            "Save a SerpApi key in the settings first.",
        )
    })?;
    Ok(Json(&*page).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportBody {
    text: String,
}

pub async fn import(ApiJson(body): ApiJson<ImportBody>) -> Result<Json<Import>, ApiError> {
    // Up to 1 MiB of text takes longer than an async thread may be busy.
    let read = tokio::task::spawn_blocking(move || import::read(&body.text));
    Ok(Json(read.await.map_err(ApiError::internal)??))
}

// ---- jobs ----

const MAX_ITEMS: usize = 100;
const MAX_TITLE: usize = 1000;
const MAX_NAME: usize = 300;
const MAX_AUTHORS: usize = 5000;
const MAX_LINK: usize = 4000;

#[derive(Serialize)]
pub struct JobList {
    jobs: Vec<Job>,
}

pub async fn list_jobs(State(state): State<AppState>) -> Result<Json<JobList>, ApiError> {
    Ok(Json(JobList {
        jobs: state.queue.run(Queue::list).await?,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateBody {
    /// Read one by one, so that a bad item does not refuse the others.
    items: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
enum Item {
    Arxiv { id: String },
    Web(WebItem),
}

#[derive(Deserialize)]
struct WebItem {
    pdf_url: String,
    title: Option<String>,
    authors: Option<Vec<String>>,
    year: Option<i32>,
    doi: Option<String>,
    page_url: Option<String>,
}

#[derive(Serialize)]
pub struct Created {
    created: Vec<Job>,
    skipped: Vec<Skipped>,
}

#[derive(Serialize)]
pub struct Skipped {
    index: usize,
    code: &'static str,
    message: String,
    job_id: Option<String>,
}

impl Skipped {
    fn new(index: usize, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            index,
            code,
            message: message.into(),
            job_id: None,
        }
    }
}

enum Wanted {
    Arxiv(ArxivId),
    Web(Box<Paper>),
}

fn read_item(queue: &Queue, item: serde_json::Value) -> Result<Wanted, String> {
    let item = serde_json::from_value(item)
        .map_err(|_| "The item has a missing or a wrong field.".to_owned())?;
    let web = match item {
        Item::Arxiv { id } => {
            let id = ArxivId::parse(&id).ok_or("This is not an arXiv id.")?;
            return Ok(Wanted::Arxiv(id));
        }
        Item::Web(web) => web,
    };
    if web.pdf_url.len() > MAX_LINK {
        return Err("The link is too long.".to_owned());
    }
    let mut url =
        Url::parse(web.pdf_url.trim()).map_err(|_| "pdf_url is not a link.".to_owned())?;
    url.set_fragment(None);
    if let Some(id) = ArxivId::from_url(&url) {
        return Ok(Wanted::Arxiv(id));
    }
    queue.check_link(&url).map_err(|e| e.to_string())?;
    let short = |text: &str, max: usize| one_line(&text.chars().take(max).collect::<String>());
    let some = |text: String| Some(text).filter(|t| !t.is_empty());
    // A link from a list has no title: then it is the name of the file.
    let title = some(short(web.title.as_deref().unwrap_or_default(), MAX_TITLE))
        .or_else(|| some(short(&file_name(&url), MAX_TITLE)))
        .unwrap_or_else(|| "Untitled".to_owned());
    let mut paper = Paper::web(&url, title);
    paper.authors = web
        .authors
        .unwrap_or_default()
        .iter()
        .take(MAX_AUTHORS)
        .filter_map(|a| some(short(a, MAX_NAME)))
        .collect();
    if web.year.is_some_and(|y| !valid_year(y)) {
        return Err("The year is not possible.".to_owned());
    }
    paper.year = web.year;
    paper.doi = web.doi.and_then(|d| some(short(&d, MAX_NAME)));
    let page = web.page_url.filter(|p| p.len() <= MAX_LINK);
    paper.page_url = page.as_deref().and_then(web_url).map(String::from);
    Ok(Wanted::Web(Box::new(paper)))
}

/// The last part of the path of a link, without `.pdf`.
fn file_name(url: &Url) -> String {
    let mut segments = url.path_segments().into_iter().flatten();
    let last = segments.rfind(|s| !s.is_empty());
    let name = percent_encoding::percent_decode_str(last.unwrap_or_default()).decode_utf8_lossy();
    let name = name.strip_suffix(".pdf").unwrap_or(&name);
    name.replace('_', " ")
}

pub async fn create_jobs(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<CreateBody>,
) -> Result<Response, ApiError> {
    if !(1..=MAX_ITEMS).contains(&body.items.len()) {
        return Err(ApiError::invalid(format!(
            "Give 1 to {MAX_ITEMS} items at once."
        )));
    }
    // Early, before arXiv is asked.
    if state.queue.run(|q| q.paper_path()).await?.is_none() {
        return Err(no_folder());
    }
    let mut skipped = Vec::new();
    let mut wanted = Vec::new();
    for (index, item) in body.items.into_iter().enumerate() {
        match read_item(&state.queue, item) {
            Ok(item) => wanted.push((index, item)),
            Err(message) => skipped.push(Skipped::new(index, "invalid_request", message)),
        }
    }
    let ids: Vec<ArxivId> = wanted
        .iter()
        .filter_map(|(_, w)| match w {
            Wanted::Arxiv(id) => Some(id.clone()),
            Wanted::Web(_) => None,
        })
        .collect();
    let mut found = state.arxiv.papers(&ids).await?.into_iter();
    let (mut indexes, mut papers) = (Vec::new(), Vec::new());
    for (index, item) in wanted {
        let paper = match item {
            Wanted::Web(paper) => Some(*paper),
            Wanted::Arxiv(_) => found.next().flatten(),
        };
        match paper {
            Some(paper) => {
                indexes.push(index);
                papers.push(paper);
            }
            None => {
                let message = "arXiv does not know this paper or this version of it.";
                skipped.push(Skipped::new(index, "paper_not_found", message));
            }
        }
    }
    let results = state.queue.run(move |q| q.add(papers)).await?;
    let mut created = Vec::new();
    for (index, result) in indexes.into_iter().zip(results) {
        match result {
            Ok(job) => created.push(job),
            Err(job_id) => {
                let message = "This paper has a job already.";
                let mut skip = Skipped::new(index, "duplicate_job", message);
                skip.job_id = Some(job_id);
                skipped.push(skip);
            }
        }
    }
    skipped.sort_by_key(|s| s.index);
    Ok((StatusCode::CREATED, Json(Created { created, skipped })).into_response())
}

pub async fn get_job(
    State(state): State<AppState>,
    ApiPath(id): ApiPath,
) -> Result<Json<Job>, ApiError> {
    Ok(Json(state.queue.run(move |q| q.get(&id)).await?))
}

pub async fn cancel_job(
    State(state): State<AppState>,
    ApiPath(id): ApiPath,
) -> Result<Json<Job>, ApiError> {
    Ok(Json(state.queue.run(move |q| q.cancel(&id)).await?))
}

pub async fn retry_job(
    State(state): State<AppState>,
    ApiPath(id): ApiPath,
) -> Result<Json<Job>, ApiError> {
    Ok(Json(state.queue.run(move |q| q.retry(&id)).await?))
}

pub async fn delete_job(
    State(state): State<AppState>,
    ApiPath(id): ApiPath,
) -> Result<StatusCode, ApiError> {
    state.queue.run(move |q| q.delete(&id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct BibtexQuery {
    id: Option<String>,
}

pub async fn bibtex(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<BibtexQuery>,
) -> Result<Response, ApiError> {
    let ids: Option<Vec<String>> = query
        .id
        .map(|ids| ids.split(',').map(|id| id.trim().to_owned()).collect());
    let text = state.queue.run(move |q| q.bibtex(ids.as_deref())).await?;
    Ok(([(CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response())
}

// ---- the PDF of a job ----

/// Size of one part that is read from the storage.
const PART: u64 = 512 * 1024;

pub async fn job_pdf(
    State(state): State<AppState>,
    ApiPath(id): ApiPath,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let place = state.queue.run(move |q| q.place_of_done(&id)).await?;
    let storage = state.queue.storage_ops().clone();
    let opened = storage.open_pdf(place.clone()).await;
    let (file, size) = opened
        .map_err(|e| ApiError::new(ErrorCode::StorageUnavailable, e.to_string()))?
        .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "The file is not there any more."))?;
    let name = utf8_percent_encode(&format!("{}.pdf", place.stem), NON_ALPHANUMERIC).to_string();
    let common = [
        (CONTENT_TYPE, "application/pdf".to_owned()),
        (ACCEPT_RANGES, "bytes".to_owned()),
        (
            CONTENT_DISPOSITION,
            format!("inline; filename*=UTF-8''{name}"),
        ),
    ];
    let range = headers.get(RANGE).and_then(|v| v.to_str().ok());
    let (status, start, end) = match range.map_or(Range::All, |r| parse_range(r, size)) {
        Range::All => (StatusCode::OK, 0, size),
        Range::Part(start, end) => (StatusCode::PARTIAL_CONTENT, start, end),
        Range::Outside => {
            let status = StatusCode::RANGE_NOT_SATISFIABLE;
            let all = [(CONTENT_RANGE, format!("bytes */{size}"))];
            return Ok((status, all).into_response());
        }
    };
    let body = Body::from_stream(parts(storage, place.root, file, start, end));
    let length = [(CONTENT_LENGTH, (end - start).to_string())];
    let mut response = (status, common, length, body).into_response();
    if status == StatusCode::PARTIAL_CONTENT
        && let Ok(value) = format!("bytes {start}-{}/{size}", end - 1).parse()
    {
        response.headers_mut().insert(CONTENT_RANGE, value);
    }
    Ok(response)
}

/// The bytes `start..end` of the file. Each part is its own call to the storage, so a
/// client that reads slowly holds no thread.
fn parts(
    storage: Storage,
    root: String,
    file: File,
    start: u64,
    end: u64,
) -> impl futures_util::Stream<Item = Result<Vec<u8>, StorageError>> {
    let state = Some((storage, root, file, start));
    futures_util::stream::unfold(state, move |state| async move {
        let (storage, root, file, at) = state?;
        if at >= end {
            return None;
        }
        let len = PART.min(end - at);
        match storage.read_part(&root, file, at, len as usize).await {
            Ok((file, data)) => Some((Ok(data), Some((storage, root, file, at + len)))),
            Err(e) => {
                tracing::warn!(error = %e, "cannot send a PDF to the end");
                Some((Err(e), None))
            }
        }
    })
}

#[derive(Debug, PartialEq, Eq)]
enum Range {
    All,
    /// The first byte, and the one after the last.
    Part(u64, u64),
    Outside,
}

/// Reads a `Range` header. What is not one valid range counts as no range.
fn parse_range(header: &str, size: u64) -> Range {
    let parse = || {
        let (start, end) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
        let number = |s: &str| {
            let s = s.trim();
            let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            // A number that is too large is after the end.
            digits.then(|| s.parse().unwrap_or(u64::MAX))
        };
        if start.trim().is_empty() {
            let last = number(end)?;
            return Some(match last {
                0 => Range::Outside,
                _ if size == 0 => Range::Outside,
                n => Range::Part(size.saturating_sub(n), size),
            });
        }
        let start = number(start)?;
        let end = match end.trim() {
            "" => size,
            end => number(end)?.saturating_add(1).min(size),
        };
        Some(if start >= size {
            Range::Outside
        } else if end <= start {
            Range::All
        } else {
            Range::Part(start, end)
        })
    };
    parse().unwrap_or(Range::All)
}

// ---- queue ----

pub async fn pause_queue(State(state): State<AppState>) -> Result<Json<QueueStatus>, ApiError> {
    Ok(Json(state.queue.run(|q| q.set_paused(true)).await?))
}

pub async fn resume_queue(State(state): State<AppState>) -> Result<Json<QueueStatus>, ApiError> {
    Ok(Json(state.queue.run(|q| q.set_paused(false)).await?))
}

// ---- settings ----

#[derive(Serialize)]
pub struct Settings {
    paper_path: Option<String>,
    allowed_roots: Vec<String>,
    scholar_key_set: bool,
    scholar_key_source: Option<KeySource>,
    scholar_searches_left: Option<u64>,
    version: &'static str,
}

pub(crate) async fn current_settings(state: AppState) -> Result<Settings, ApiError> {
    let paper_path = state.queue.run(|q| q.paper_path()).await?;
    let key = state.scholar.key_info();
    let roots = state.config.allowed_roots.iter();
    Ok(Settings {
        paper_path,
        allowed_roots: roots.map(|p| p.to_string_lossy().into_owned()).collect(),
        scholar_key_set: key.source.is_some(),
        scholar_key_source: key.source,
        scholar_searches_left: key.searches_left,
        version: VERSION,
    })
}

pub async fn get_settings(State(state): State<AppState>) -> Result<Json<Settings>, ApiError> {
    Ok(Json(current_settings(state).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsBody {
    paper_path: String,
}

pub async fn put_settings(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<SettingsBody>,
) -> Result<Json<Settings>, ApiError> {
    let path = state
        .queue
        .storage_ops()
        .check_root(&body.paper_path)
        .await?;
    state.queue.run(move |q| q.set_paper_path(&path)).await?;
    state.queue.refresh_storage().await?;
    Ok(Json(current_settings(state).await?))
}

// ---- storage ----

pub async fn get_storage(State(state): State<AppState>) -> Result<Json<StorageStatus>, ApiError> {
    Ok(Json(state.queue.run(|q| Ok(q.storage())).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathBody {
    path: String,
}

pub async fn test_storage(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<PathBody>,
) -> Result<Json<StorageTest>, ApiError> {
    Ok(Json(state.queue.storage_ops().test(&body.path).await?))
}

pub async fn initialize_storage(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<PathBody>,
) -> Result<Json<StorageTest>, ApiError> {
    let result = state.queue.storage_ops().initialize(&body.path).await?;
    // The configured folder may be this one: show its new state at once.
    state.queue.refresh_storage().await?;
    Ok(Json(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        for (header, want) in [
            ("bytes=0-9", Range::Part(0, 10)),
            ("bytes=90-", Range::Part(90, 100)),
            ("bytes=90-999", Range::Part(90, 100)),
            ("bytes=-10", Range::Part(90, 100)),
            ("bytes=-1000", Range::Part(0, 100)),
            ("bytes=99-99", Range::Part(99, 100)),
            ("bytes=100-", Range::Outside),
            ("bytes=99999999999999999999-", Range::Outside),
            ("bytes=-0", Range::Outside),
            ("bytes=5-4", Range::All),
            ("bytes=0-1,5-6", Range::All),
            ("bytes=a-b", Range::All),
            ("bytes=-", Range::All),
            ("items=0-1", Range::All),
        ] {
            assert_eq!(parse_range(header, 100), want, "{header}");
        }
        assert_eq!(parse_range("bytes=0-", 0), Range::Outside);
        assert_eq!(parse_range("bytes=-5", 0), Range::Outside);
    }

    #[test]
    fn file_names() {
        for (url, want) in [
            ("https://example.org/a/My%20paper_1.pdf?x=1", "My paper 1"),
            ("https://example.org/a/", "a"),
            ("https://example.org/", ""),
        ] {
            assert_eq!(file_name(&Url::parse(url).unwrap()), want);
        }
    }
}
