//! Gets the PDF of one paper to a file on the local disk, and checks it.
//!
//! Dropping the future of [`Downloads::fetch`] stops it at once, at any point.

use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::Response;
use reqwest::header::CONTENT_LENGTH;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::config::Config;
use crate::db::{JobError, Verified, rfc3339_in};
use crate::net::{self, Downloader, Hop, LinkError, OpenError, Reach};
use crate::paper::{Paper, Source};
use crate::sources::arxiv::is_arxiv_host;
use crate::storage::lock;

/// A PDF has `%PDF-` near its start and `%%EOF` near its end. Some files have other
/// bytes around them.
const START_MARK: &[u8] = b"%PDF-";
const START_RANGE: usize = 1024;
const END_MARK: &[u8] = b"%%EOF";
const END_RANGE: usize = 2048;

/// Limits of downloads. Tests shorten them.
#[derive(Debug, Clone)]
pub struct Options {
    pub max_bytes: u64,
    /// Longest time without any data.
    pub idle_timeout: Duration,
    /// Longest time for one file.
    pub total_timeout: Duration,
    /// Tries when the network fails.
    pub attempts: u32,
    /// Wait before the second try. It doubles for each other one.
    pub backoff: Duration,
    /// Waits when the source refuses, and how long they are when it does not say it.
    pub limit_waits: u32,
    pub limit_wait: Duration,
    pub limit_wait_max: Duration,
    /// All these waits together for a web paper: one busy server must not hold the queue.
    pub web_wait_max: Duration,
    /// Lets web papers come from this computer. Only for tests: no variable sets it.
    pub allow_loopback: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            max_bytes: 300 * 1024 * 1024,
            idle_timeout: Duration::from_secs(60),
            total_timeout: Duration::from_secs(30 * 60),
            attempts: 4,
            backoff: Duration::from_secs(2),
            limit_waits: 8,
            limit_wait: Duration::from_secs(60),
            limit_wait_max: Duration::from_secs(60 * 60),
            web_wait_max: Duration::from_secs(10 * 60),
            allow_loopback: false,
        }
    }
}

/// Why a running job does not go on at the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitReason {
    StorageUnavailable,
    SourceRateLimited,
    NetworkRetry,
}

/// What can be seen of a running job.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub total: Option<u64>,
    pub done: u64,
    /// All bytes of all tries, for the speed.
    pub received: u64,
    pub speed: u64,
    pub attempts: u32,
    pub wait: Option<WaitReason>,
}

/// The running job, shared by its download and the requests about it.
pub struct Live {
    pub job_id: String,
    /// Cancelled by the user or by the end of the server.
    pub stop: CancellationToken,
    progress: Mutex<Progress>,
}

impl Live {
    pub fn new(job_id: &str, stop: CancellationToken) -> Self {
        Self {
            job_id: job_id.to_owned(),
            stop,
            progress: Mutex::default(),
        }
    }

    pub fn progress(&self) -> Progress {
        lock(&self.progress).clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut Progress)) {
        f(&mut lock(&self.progress));
    }
}

/// A complete, checked file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub size: u64,
    pub sha256: String,
    pub verified: Verified,
}

enum Failure {
    /// Another try would not help.
    Final(JobError),
    /// The file is not complete: one more try.
    Incomplete(JobError),
    Network(JobError),
    Limited(Limited),
}

/// The source asks for a pause.
struct Limited {
    /// Its length, when the source says it.
    pause: Option<Duration>,
    /// arXiv said it, also for a web paper whose link leads there.
    arxiv: bool,
}

fn error(code: &'static str, message: impl Into<String>) -> JobError {
    JobError {
        code,
        message: message.into(),
    }
}

/// The pause between two requests to arXiv, for all jobs.
struct Pace {
    delay: Duration,
    /// When the next one can start, for the clock here and as text for people.
    next: Mutex<Option<(Instant, String)>>,
}

impl Pace {
    /// No request before this time has passed. Never makes an earlier pause shorter.
    fn hold(&self, pause: Duration) {
        let at = Instant::now() + pause;
        let mut next = lock(&self.next);
        if next.as_ref().is_none_or(|(there, _)| *there < at) {
            *next = Some((at, rfc3339_in(pause)));
        }
    }

    fn must_wait(&self) -> Option<(Duration, String)> {
        let next = lock(&self.next).clone();
        next.map(|(at, text)| (at.saturating_duration_since(Instant::now()), text))
            .filter(|(wait, _)| !wait.is_zero())
    }
}

/// Counts one request to arXiv, however it ends.
struct Visit<'a>(&'a Pace);

impl Drop for Visit<'_> {
    fn drop(&mut self) {
        self.0.hold(self.0.delay);
    }
}

pub struct Downloads {
    arxiv: Downloader,
    web: Downloader,
    arxiv_base: Url,
    pace: Pace,
    options: Options,
}

impl Downloads {
    pub fn new(config: &Config, options: Options) -> Result<Self, reqwest::Error> {
        let (idle, total) = (options.idle_timeout, options.total_timeout);
        let arxiv = if config.arxiv_base_custom {
            Reach::Any
        } else {
            Reach::Public
        };
        let web = if options.allow_loopback {
            Reach::PublicAndLoopback
        } else {
            Reach::Public
        };
        Ok(Self {
            arxiv: Downloader::new(arxiv, true, idle, total)?,
            web: Downloader::new(web, false, idle, total)?,
            arxiv_base: config.arxiv_base.clone(),
            pace: Pace {
                delay: config.arxiv_delay,
                next: Mutex::default(),
            },
            options,
        })
    }

    /// Checks the link of a web paper without the network.
    pub fn check_link(&self, url: &Url) -> Result<(), LinkError> {
        self.web.check(url)
    }

    /// How long the download of this paper must wait, and until when.
    pub fn must_wait(&self, paper: &Paper) -> Option<(Duration, String)> {
        let url = self.url(paper).ok()?;
        self.is_arxiv(&url).then(|| self.pace.must_wait())?
    }

    /// Whether a link leads to arXiv. The job can be of any source: the pace is one.
    fn is_arxiv(&self, url: &Url) -> bool {
        url.origin() == self.arxiv_base.origin() || url.host_str().is_some_and(is_arxiv_host)
    }

    fn url(&self, paper: &Paper) -> Result<Url, JobError> {
        let bad = || error("internal", "The paper has no usable link.");
        let Some(id) = paper.arxiv() else {
            return Url::parse(&paper.pdf_url).map_err(|_| bad());
        };
        let base = self.arxiv_base.as_str().trim_end_matches('/');
        Url::parse(&format!("{base}/pdf/{id}")).map_err(|_| bad())
    }

    /// Downloads the PDF of `paper` to `target`, with all the tries it needs.
    pub async fn fetch(
        &self,
        paper: &Paper,
        target: &Path,
        live: &Live,
    ) -> Result<Fetched, JobError> {
        let url = self.url(paper)?;
        let options = &self.options;
        let from = match paper.source {
            Source::Arxiv => &self.arxiv,
            Source::Web => &self.web,
        };
        let (mut failed, mut incomplete, mut limited) = (0, 0, 0);
        // How long the waits for a source that refuses can still be.
        let mut patience = match paper.source {
            Source::Arxiv => Duration::MAX,
            Source::Web => options.web_wait_max,
        };
        loop {
            while let Some((wait, _)) = self.must_wait(paper) {
                tokio::time::sleep(wait).await;
            }
            live.update(|p| {
                p.attempts += 1;
                (p.total, p.done, p.wait) = (None, 0, None);
            });
            let result = self.try_once(from, &url, target, live, patience).await;
            let doubled = |first: Duration, n: u32| first.saturating_mul(1 << (n - 1).min(16));
            let (wait, reason) = match result {
                Ok(fetched) => return Ok(fetched),
                Err(Failure::Final(e)) => return Err(e),
                Err(Failure::Incomplete(e)) => {
                    incomplete += 1;
                    if incomplete > 1 {
                        return Err(e);
                    }
                    (options.backoff, WaitReason::NetworkRetry)
                }
                Err(Failure::Network(e)) => {
                    failed += 1;
                    if failed >= options.attempts {
                        return Err(e);
                    }
                    (doubled(options.backoff, failed), WaitReason::NetworkRetry)
                }
                Err(Failure::Limited(limit)) => {
                    limited += 1;
                    let wait = limit
                        .pause
                        .unwrap_or_else(|| doubled(options.limit_wait, limited))
                        .max(options.limit_wait.min(Duration::from_secs(1)))
                        .min(options.limit_wait_max);
                    if limit.arxiv {
                        // Also for the next jobs, when this one ends before.
                        self.pace.hold(wait);
                    }
                    if limited > options.limit_waits || wait > patience {
                        let message = "The source refused the download too often (rate limit).";
                        return Err(error("source_unavailable", message));
                    }
                    patience -= wait;
                    (wait, WaitReason::SourceRateLimited)
                }
            };
            tracing::info!(job = live.job_id, ?reason, ?wait, "the download waits");
            live.update(|p| p.wait = Some(reason));
            tokio::time::sleep(wait).await;
        }
    }

    async fn try_once(
        &self,
        from: &Downloader,
        url: &Url,
        target: &Path,
        live: &Live,
        patience: Duration,
    ) -> Result<Fetched, Failure> {
        let mut at = url.clone();
        for _ in 0..=net::MAX_REDIRECTS {
            // Until the end of the file: the pause starts after it.
            let _visit = self.visit(&at, live, patience).await?;
            match from.get(url, &at).await.map_err(open_failure)? {
                Hop::To(next) => at = next,
                Hop::Answer(response) => {
                    check_status(&response, self.is_arxiv(&at))?;
                    return self.receive(response, target, live).await;
                }
            }
        }
        Err(open_failure(OpenError::Link(LinkError::Redirects)))
    }

    /// Waits until a request to this address can start.
    async fn visit(
        &self,
        at: &Url,
        live: &Live,
        patience: Duration,
    ) -> Result<Option<Visit<'_>>, Failure> {
        if !self.is_arxiv(at) {
            return Ok(None);
        }
        while let Some((wait, _)) = self.pace.must_wait() {
            if wait > patience {
                return Err(Failure::Limited(Limited {
                    pause: Some(wait),
                    arxiv: true,
                }));
            }
            live.update(|p| p.wait = Some(WaitReason::SourceRateLimited));
            tokio::time::sleep(wait).await;
        }
        live.update(|p| p.wait = None);
        Ok(Some(Visit(&self.pace)))
    }

    fn too_large(&self) -> Failure {
        let limit = self.options.max_bytes / (1024 * 1024);
        Failure::Final(error(
            "too_large",
            format!("The file is larger than {limit} MiB."),
        ))
    }

    async fn receive(
        &self,
        mut response: Response,
        target: &Path,
        live: &Live,
    ) -> Result<Fetched, Failure> {
        let length = response.headers().get(CONTENT_LENGTH);
        let announced = length.and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        if announced.is_some_and(|n| n > self.options.max_bytes) {
            return Err(self.too_large());
        }
        live.update(|p| p.total = announced);
        let not_a_pdf = || {
            let message = "The link gives something else than a PDF file.";
            Failure::Final(error("not_a_pdf", message))
        };
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(target)
            .map_err(|e| disk_failure(&e))?;
        let mut file = tokio::io::BufWriter::new(tokio::fs::File::from_std(file));
        let mut hash = Sha256::new();
        let mut size = 0;
        let (mut start, mut end) = (Vec::new(), Vec::new());
        let mut checked = false;
        while let Some(chunk) = response.chunk().await.map_err(|e| network_failure(&e))? {
            size += chunk.len() as u64;
            if size > self.options.max_bytes {
                return Err(self.too_large());
            }
            if !checked {
                let missing = START_RANGE.saturating_sub(start.len()).min(chunk.len());
                start.extend_from_slice(&chunk[..missing]);
                checked = contains(&start, START_MARK);
                // Enough to know: the rest of a web page is not worth the time.
                if !checked && start.len() == START_RANGE {
                    return Err(not_a_pdf());
                }
            }
            end.extend_from_slice(&chunk[chunk.len().saturating_sub(END_RANGE)..]);
            end.drain(..end.len().saturating_sub(END_RANGE));
            hash.update(&chunk);
            file.write_all(&chunk).await.map_err(|e| disk_failure(&e))?;
            live.update(|p| {
                p.done = size;
                p.received += chunk.len() as u64;
            });
        }
        file.flush().await.map_err(|e| disk_failure(&e))?;
        if !checked {
            return Err(not_a_pdf());
        }
        let cut_off = announced.is_some_and(|n| n != size);
        if cut_off || !contains(&end, END_MARK) {
            let message = "The file ends too early: it is not complete.";
            return Err(Failure::Incomplete(error("incomplete", message)));
        }
        let verified = match announced {
            Some(_) => Verified::Size,
            None => Verified::Format,
        };
        Ok(Fetched {
            size,
            sha256: hex::encode(hash.finalize()),
            verified,
        })
    }
}

fn contains(data: &[u8], mark: &[u8]) -> bool {
    data.windows(mark.len()).any(|w| w == mark)
}

fn open_failure(e: OpenError) -> Failure {
    match e {
        OpenError::Link(e @ (LinkError::Redirects | LinkError::BadRedirect)) => {
            Failure::Final(error("source_unavailable", e.to_string()))
        }
        OpenError::Link(e) => Failure::Final(error("forbidden_address", e.to_string())),
        OpenError::Network(e) => network_failure(&e),
    }
}

fn check_status(response: &Response, arxiv: bool) -> Result<(), Failure> {
    let status = response.status();
    let pause = net::retry_after(response.headers()).map(Duration::from_secs);
    let limited = || Err(Failure::Limited(Limited { pause, arxiv }));
    let message = format!("The source answered with status {}.", status.as_u16());
    match status.as_u16() {
        200 => Ok(()),
        429 => limited(),
        503 if pause.is_some() => limited(),
        404 | 410 => Err(Failure::Final(error(
            "paper_not_found",
            "The source does not have this file.",
        ))),
        408 | 500.. => Err(Failure::Network(error("source_unavailable", message))),
        _ => Err(Failure::Final(error("source_unavailable", message))),
    }
}

/// The error never has the URL in it: a link can have a secret of the user.
fn network_failure(e: &reqwest::Error) -> Failure {
    if e.is_timeout() {
        return Failure::Network(error(
            "source_unavailable",
            "The source did not answer in time.",
        ));
    }
    if ended_early(e) {
        return Failure::Incomplete(error(
            "incomplete",
            "The connection ended before the file was complete.",
        ));
    }
    let message = if e.is_connect() {
        "Could not reach the source."
    } else {
        "The connection to the source failed."
    };
    Failure::Network(error("source_unavailable", message))
}

/// Whether the body was shorter than its announced length.
fn ended_early(e: &reqwest::Error) -> bool {
    if !e.is_body() && !e.is_decode() {
        return false;
    }
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(e) = cause {
        let io = e.downcast_ref::<io::Error>();
        if io.is_some_and(|e| e.kind() == io::ErrorKind::UnexpectedEof) {
            return true;
        }
        cause = e.source();
    }
    false
}

/// An error of the local disk.
fn disk_failure(e: &io::Error) -> Failure {
    tracing::error!(error = %e, "cannot write to the data folder");
    Failure::Final(match e.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => error(
            "insufficient_space",
            "The data folder of the server has no free space.",
        ),
        _ => error("internal", "Cannot write to the data folder of the server."),
    })
}
