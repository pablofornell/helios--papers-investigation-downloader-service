//! HTTP API: error type, shared state, extractors and the router.
//!
//! Every route of `docs/api.md` is added to `protected` in [`router`]; everything there
//! needs a session. The handlers live in [`crate::routes`], [`crate::key`] and
//! [`crate::events`], the web interface in [`crate::web`].

use std::sync::Arc;
use std::time::Duration;

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router, middleware};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::auth::{self, Auth};
use crate::config::Config;
use crate::db::{Db, DbError};
use crate::download::{self, Downloads};
use crate::key::{self, KeyFile};
use crate::queue::{self, Queue};
use crate::sources::SourceError;
use crate::sources::arxiv::{self, Arxiv};
use crate::sources::scholar::{KeySource, Scholar};
use crate::storage::{FsHook, Limits, Storage};
use crate::web::{self, Assets};
use crate::{events, routes};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// A text of 1 MiB can be longer as JSON, with its escapes.
const IMPORT_BODY_LIMIT: usize = 8 * 1024 * 1024;

// ---- errors ----

/// Error codes of the API contract (`docs/api.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    InvalidRequest,
    InvalidPath,
    PathNotAllowed,
    InvalidKey,
    Unauthorized,
    InvalidPassword,
    ForbiddenOrigin,
    NotFound,
    PaperNotFound,
    InvalidState,
    NotInitialized,
    ScholarKeyMissing,
    UnsupportedMediaType,
    RateLimited,
    SourceUnavailable,
    StorageUnavailable,
    SourceRateLimited,
    Internal,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::InvalidPath => "invalid_path",
            Self::PathNotAllowed => "path_not_allowed",
            Self::InvalidKey => "invalid_key",
            Self::Unauthorized => "unauthorized",
            Self::InvalidPassword => "invalid_password",
            Self::ForbiddenOrigin => "forbidden_origin",
            Self::NotFound => "not_found",
            Self::PaperNotFound => "paper_not_found",
            Self::InvalidState => "invalid_state",
            Self::NotInitialized => "not_initialized",
            Self::ScholarKeyMissing => "scholar_key_missing",
            Self::UnsupportedMediaType => "unsupported_media_type",
            Self::RateLimited => "rate_limited",
            Self::SourceUnavailable => "source_unavailable",
            Self::StorageUnavailable => "storage_unavailable",
            Self::SourceRateLimited => "source_rate_limited",
            Self::Internal => "internal",
        }
    }

    pub fn status(self) -> StatusCode {
        match self {
            Self::InvalidRequest | Self::InvalidPath | Self::PathNotAllowed | Self::InvalidKey => {
                StatusCode::BAD_REQUEST
            }
            Self::Unauthorized | Self::InvalidPassword => StatusCode::UNAUTHORIZED,
            Self::ForbiddenOrigin => StatusCode::FORBIDDEN,
            Self::NotFound | Self::PaperNotFound => StatusCode::NOT_FOUND,
            Self::InvalidState | Self::NotInitialized | Self::ScholarKeyMissing => {
                StatusCode::CONFLICT
            }
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::SourceUnavailable => StatusCode::BAD_GATEWAY,
            Self::StorageUnavailable | Self::SourceRateLimited => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// An API error; renders as `{"error":{"code":"...","message":"..."}}`.
#[derive(Debug)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    /// Seconds for the `Retry-After` header.
    pub retry_after: Option<u64>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retry_after: None,
        }
    }

    pub fn with_retry_after(mut self, seconds: u64) -> Self {
        self.retry_after = Some(seconds);
        self
    }

    /// Logs the cause and answers with a generic 500 that leaks nothing.
    pub fn internal(cause: impl std::fmt::Display) -> Self {
        tracing::error!(%cause, "internal error");
        Self::new(ErrorCode::Internal, "Internal error.")
    }

    pub fn not_found() -> Self {
        Self::new(ErrorCode::NotFound, "Not found.")
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidRequest, message)
    }
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorDetail<'a>,
}

#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: &'a str,
    message: &'a str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.code.as_str(),
                message: &self.message,
            },
        };
        let mut response = (self.code.status(), Json(body)).into_response();
        if let Some(secs) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(secs));
        }
        response
    }
}

impl From<SourceError> for ApiError {
    fn from(e: SourceError) -> Self {
        let message = e.to_string();
        match e {
            SourceError::Invalid(_) => Self::invalid(message),
            SourceError::RateLimited { retry_after, .. } => {
                Self::new(ErrorCode::SourceRateLimited, message).with_retry_after(retry_after)
            }
            SourceError::Unavailable(_) => Self::new(ErrorCode::SourceUnavailable, message),
            SourceError::KeyRefused => Self::new(ErrorCode::InvalidKey, message),
        }
    }
}

impl From<DbError> for ApiError {
    fn from(e: DbError) -> Self {
        Self::internal(e)
    }
}

// ---- extractors that fail with contract errors ----

/// `axum::extract::Query` whose rejection is an [`ApiError`].
pub struct ApiQuery<T>(pub T);

impl<S, T> FromRequestParts<S> for ApiQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Query::<T>::from_request_parts(parts, state)
            .await
            .map(|Query(v)| Self(v))
            .map_err(|e: QueryRejection| ApiError::new(ErrorCode::InvalidRequest, e.body_text()))
    }
}

/// `axum::Json` as a request extractor whose rejection is an [`ApiError`]. The messages
/// are fixed: those of `serde` quote the body, which can hold a key or a password.
pub struct ApiJson<T>(pub T);

impl<S, T> FromRequest<S> for ApiJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        Json::<T>::from_request(req, state)
            .await
            .map(|Json(v)| Self(v))
            .map_err(|e: JsonRejection| {
                if e.status() == StatusCode::UNSUPPORTED_MEDIA_TYPE {
                    let message = "The body must have the type application/json.";
                    ApiError::new(ErrorCode::UnsupportedMediaType, message)
                } else {
                    let message = "The body of the request is not valid.";
                    ApiError::new(ErrorCode::InvalidRequest, message)
                }
            })
    }
}

/// A single path segment (a job id) whose rejection is an [`ApiError`].
pub struct ApiPath(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ApiPath {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        Path::<String>::from_request_parts(parts, state)
            .await
            .map(|Path(v)| Self(v))
            .map_err(|_: PathRejection| ApiError::not_found())
    }
}

// ---- state and router ----

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub arxiv: Arxiv,
    pub scholar: Scholar,
    pub auth: Arc<Auth>,
    pub queue: Queue,
    /// Cancelled when the server starts to stop: event streams end at once, so
    /// that the graceful shutdown of the HTTP server does not wait for them.
    pub shutdown: CancellationToken,
    /// Time between two `ping` events of a stream (tests shorten it).
    pub ping_interval: Duration,
    /// The web UI files.
    pub assets: Arc<dyn Assets>,
    /// The SerpApi key saved in the interface.
    pub key_file: KeyFile,
}

/// Limits and times. The defaults are for real use; tests shorten them.
#[derive(Clone)]
pub struct Options {
    pub limits: Limits,
    pub fs_hook: Option<FsHook>,
    pub arxiv: arxiv::Options,
    pub scholar_timeout: Duration,
    pub download: download::Options,
    pub queue: queue::Options,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            fs_hook: None,
            arxiv: arxiv::Options::default(),
            scholar_timeout: Duration::from_secs(45),
            download: download::Options::default(),
            queue: queue::Options::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("cannot set up an HTTP client: {0}")]
    Client(#[from] reqwest::Error),
    #[error("cannot start the download queue: {0}")]
    Queue(#[from] queue::StartError),
}

impl AppState {
    /// Starts the download queue on the runtime `engine`.
    pub fn new(config: Config, db: Db, engine: &Handle) -> Result<Self, StartError> {
        Self::with_options(config, db, Options::default(), engine)
    }

    pub fn with_options(
        config: Config,
        db: Db,
        options: Options,
        engine: &Handle,
    ) -> Result<Self, StartError> {
        let scholar = Scholar::new(&config.serpapi_base, options.scholar_timeout)?;
        let key_file = KeyFile::new(&config.data_dir);
        let saved = key_file.load().map(|key| (key, KeySource::Ui));
        let env = || Some((config.serpapi_key.clone()?, KeySource::Env));
        scholar.set_key(saved.or_else(env), None);
        let roots = config.allowed_roots.clone();
        let queue = Queue::start(
            db,
            Downloads::new(&config, options.download)?,
            Storage::new(roots, options.limits, options.fs_hook),
            &config.data_dir,
            options.queue,
            engine,
        )?;
        Ok(Self {
            arxiv: Arxiv::new(&config.arxiv_api_base, options.arxiv)?,
            scholar,
            auth: Arc::new(Auth::new(&config.password)),
            queue,
            shutdown: CancellationToken::new(),
            ping_interval: events::PING_INTERVAL,
            assets: Arc::new(web::Embedded),
            key_file,
            config: Arc::new(config),
        })
    }
}

pub fn router(state: AppState) -> Router {
    let import = post(routes::import).layer(DefaultBodyLimit::max(IMPORT_BODY_LIMIT));
    // Routes that need a session. The layer also covers the fallback, so an
    // unknown path without a session answers 401, with one 404.
    let protected = Router::new()
        .route("/logout", post(auth::logout))
        .route("/search", get(routes::search))
        .route("/paper", get(routes::paper))
        .route("/match", get(routes::match_title))
        .route("/scholar", get(routes::scholar))
        .route("/scholar/key", put(key::put_key).delete(key::delete_key))
        .route("/import", import)
        .route("/jobs", get(routes::list_jobs).post(routes::create_jobs))
        .route(
            "/jobs/{id}",
            get(routes::get_job).delete(routes::delete_job),
        )
        .route("/jobs/{id}/cancel", post(routes::cancel_job))
        .route("/jobs/{id}/retry", post(routes::retry_job))
        .route("/jobs/{id}/pdf", get(routes::job_pdf))
        .route("/bibtex", get(routes::bibtex))
        .route("/queue/pause", post(routes::pause_queue))
        .route("/queue/resume", post(routes::resume_queue))
        .route(
            "/settings",
            get(routes::get_settings).put(routes::put_settings),
        )
        .route("/storage", get(routes::get_storage))
        .route("/storage/test", post(routes::test_storage))
        .route("/storage/initialize", post(routes::initialize_storage))
        .route("/events", get(events::events))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ));

    let api = Router::new()
        .route("/health", get(health))
        .route("/login", post(auth::login))
        .merge(protected)
        .method_not_allowed_fallback(not_found)
        .layer(middleware::from_fn(auth::guard))
        // Outermost, so that errors of the guard and the session check get it too.
        .layer(middleware::map_response(web::no_store));

    Router::new()
        .nest("/api", api)
        .fallback(web::serve)
        .layer(middleware::map_response(web::security_headers))
        .layer(
            // Method and URI only; headers (cookies) and bodies (keys) are never logged.
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .with_state(state)
}

async fn not_found() -> ApiError {
    ApiError::not_found()
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok", "service": "pids", "version": VERSION }))
}
