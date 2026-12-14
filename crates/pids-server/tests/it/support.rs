//! A fake internet (arXiv API, arXiv PDFs, SerpApi and a web host, all on one port) and a
//! running PIDS server that uses it.

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, Response, StatusCode, Uri};
use futures_util::StreamExt;
use pids_server::api::{self, AppState, Options};
use pids_server::config::Config;
use pids_server::db::Db;
use pids_server::sources::arxiv;
use pids_server::{download, queue, storage};
use serde_json::{Value, json};
use tokio::net::TcpListener;

pub const PASSWORD: &str = "test-password";

// ---- the fake internet ----

#[derive(Debug, Clone)]
pub struct Recorded {
    pub url: String,
    pub headers: HeaderMap,
    pub start: Instant,
    pub end: Option<Instant>,
}

impl Recorded {
    pub fn query(&self, name: &str) -> Option<String> {
        let url = url::Url::parse(&format!("http://x{}", self.url)).unwrap();
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    }
}

#[derive(Debug, Clone)]
pub enum Reply {
    /// Status, headers and a body with its length.
    Full(u16, Vec<(&'static str, String)>, Vec<u8>),
    /// The body without its length.
    Chunked(Vec<u8>),
    /// Sends this much and then nothing more, or ends if the last part is false.
    Partial {
        announced: usize,
        body: Vec<u8>,
        hang: bool,
    },
    /// No answer at all.
    Never,
    /// This one, after a while.
    Late(Duration, Box<Reply>),
}

pub fn late(ms: u64, reply: Reply) -> Reply {
    Reply::Late(Duration::from_millis(ms), Box::new(reply))
}

pub fn status(code: u16) -> Reply {
    Reply::Full(code, vec![], b"some text".to_vec())
}

pub fn limited(retry_after: Option<u64>) -> Reply {
    let headers = retry_after.map(|s| ("retry-after", s.to_string()));
    Reply::Full(
        429,
        headers.into_iter().collect(),
        b"Rate exceeded.".to_vec(),
    )
}

pub fn ok(body: impl Into<Vec<u8>>) -> Reply {
    Reply::Full(200, vec![], body.into())
}

pub fn redirect(to: &str) -> Reply {
    Reply::Full(302, vec![("location", to.to_owned())], vec![])
}

/// A small file with the marks of a PDF.
pub fn pdf(text: &str) -> Vec<u8> {
    let filler = "0123456789abcdef".repeat(300);
    format!("%PDF-1.5\n{text}\n{filler}\n%%EOF\n").into_bytes()
}

#[derive(Clone)]
pub struct Fake {
    pub addr: SocketAddr,
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    requests: Vec<Recorded>,
    /// By path, in their order. The last one stays.
    replies: HashMap<String, VecDeque<Reply>>,
    /// Papers that arXiv knows: id, newest version, title.
    papers: Vec<(String, u32, String)>,
    total: Option<usize>,
}

/// Archives that arXiv never had. One such id spoils the answer for all.
const BAD_ARCHIVES: [&str; 2] = ["foo-bar/", "bar-foo/"];

impl Fake {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fake = Self {
            addr: listener.local_addr().unwrap(),
            inner: Arc::default(),
        };
        fake.know("1706.03762", 7, "Attention Is All You Need");
        fake.know("1810.04805", 2, "BERT: Pre-training of Deep Transformers");
        fake.know(
            "cond-mat/0011267",
            1,
            "The electronic structure of cuprates",
        );
        let app = Router::new().fallback(answer).with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        fake
    }

    /// On the server of arXiv.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// On another web server: the same one by another name.
    pub fn web(&self, path: &str) -> String {
        format!("http://localhost:{}{path}", self.addr.port())
    }

    pub fn know(&self, id: &str, version: u32, title: &str) {
        let paper = (id.to_owned(), version, title.to_owned());
        self.inner.lock().unwrap().papers.push(paper);
    }

    pub fn set_total(&self, total: usize) {
        self.inner.lock().unwrap().total = Some(total);
    }

    /// What the path answers from now on. The last reply repeats.
    pub fn on(&self, path: &str, replies: impl IntoIterator<Item = Reply>) {
        let replies = replies.into_iter().collect();
        let mut inner = self.inner.lock().unwrap();
        inner.replies.insert(path.to_owned(), replies);
    }

    /// The path behaves as at the start again.
    pub fn reset(&self, path: &str) {
        self.inner.lock().unwrap().replies.remove(path);
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.inner.lock().unwrap().requests.clone()
    }

    pub fn requests_to(&self, path: &str) -> Vec<Recorded> {
        let mut all = self.requests();
        all.retain(|r| r.url.split('?').next() == Some(path));
        all
    }
}

fn feed(total: usize, entries: &str) -> Reply {
    ok(format!(
        "<?xml version='1.0' encoding='UTF-8'?>\n\
         <feed xmlns:opensearch=\"http://a9.com/-/spec/opensearch/1.1/\" \
         xmlns:arxiv=\"http://arxiv.org/schemas/atom\" xmlns=\"http://www.w3.org/2005/Atom\">\
         <title>arXiv Query</title><opensearch:totalResults>{total}</opensearch:totalResults>\
         {entries}</feed>"
    ))
}

fn entry(id: &str, version: u32, title: &str) -> String {
    format!(
        "<entry><id>http://arxiv.org/abs/{id}v{version}</id><title>{title}</title>\
         <updated>2023-08-02T00:41:18Z</updated><published>2017-06-12T17:57:34Z</published>\
         <summary>An abstract.</summary><category term=\"cs.CL\"/>\
         <arxiv:primary_category term=\"cs.CL\"/>\
         <author><name>Ashish Vaswani</name></author></entry>"
    )
}

impl Inner {
    fn arxiv_api(&self, request: &Recorded) -> Reply {
        let number = |name| request.query(name).map(|v| v.parse::<usize>().unwrap());
        let Some(ids) = request.query("id_list") else {
            let start = number("start").unwrap();
            let page = self.papers.iter().skip(start);
            let page = page.take(number("max_results").unwrap());
            let entries: String = page.map(|(id, v, title)| entry(id, *v, title)).collect();
            return feed(self.total.unwrap_or(self.papers.len()), &entries);
        };
        let mut entries = String::new();
        for id in ids.split(',') {
            if BAD_ARCHIVES.iter().any(|a| id.starts_with(a)) {
                // As arXiv does it: only the first one, with status 400.
                let error = format!(
                    "<entry><id>https://arxiv.org/api/errors#incorrect_id_format_for_{id}</id>\
                     <title>Error</title><summary>incorrect id format for {id}</summary></entry>"
                );
                let Reply::Full(_, headers, body) = feed(1, &error) else {
                    unreachable!()
                };
                return Reply::Full(400, headers, body);
            }
            for (known, newest, title) in &self.papers {
                if id == known {
                    entries += &entry(known, *newest, title);
                }
                for v in 1..=*newest {
                    if id == format!("{known}v{v}") {
                        entries += &entry(known, v, title);
                    }
                }
            }
        }
        feed(entries.matches("<entry>").count(), &entries)
    }

    fn default_reply(&self, path: &str, request: &Recorded) -> Reply {
        match path {
            "/api/query" => self.arxiv_api(request),
            "/account.json" => match request.query("api_key").unwrap().as_str() {
                key if key.starts_with("good") => {
                    ok(json!({"account_email": "x@example.org", "api_key": key,
                              "total_searches_left": 240})
                    .to_string())
                }
                _ => Reply::Full(
                    401,
                    vec![],
                    json!({"error": "Invalid API key."}).to_string().into(),
                ),
            },
            _ if path.starts_with("/pdf/") => {
                // Like arXiv: the ETag looks like a checksum, but it is not the one of the file.
                let etag = format!("\"sha256:{}\"", "ab".repeat(32));
                Reply::Full(200, vec![("etag", etag)], pdf(path))
            }
            _ => status(404),
        }
    }
}

async fn answer(State(fake): State<Fake>, uri: Uri, headers: HeaderMap) -> Response<Body> {
    let path = uri.path().to_owned();
    let (index, reply) = {
        let mut inner = fake.inner.lock().unwrap();
        let request = Recorded {
            url: uri.to_string(),
            headers,
            start: Instant::now(),
            end: None,
        };
        let reply = match inner.replies.get_mut(&path) {
            Some(q) if q.len() > 1 => q.pop_front().unwrap(),
            Some(q) => q[0].clone(),
            None => inner.default_reply(&path, &request),
        };
        inner.requests.push(request);
        (inner.requests.len() - 1, reply)
    };
    let reply = match reply {
        Reply::Late(time, reply) => {
            tokio::time::sleep(time).await;
            *reply
        }
        reply => reply,
    };
    let response = match reply {
        Reply::Late(..) => unreachable!(),
        Reply::Never => std::future::pending().await,
        Reply::Full(code, headers, body) => {
            let mut response = Response::new(Body::from(body));
            *response.status_mut() = StatusCode::from_u16(code).unwrap();
            for (name, value) in headers {
                response.headers_mut().insert(name, value.parse().unwrap());
            }
            response
        }
        Reply::Chunked(body) => {
            let parts: Vec<_> = body.chunks(1000).map(Bytes::copy_from_slice).collect();
            let parts = parts.into_iter().map(Ok::<_, std::io::Error>);
            Response::new(Body::from_stream(futures_util::stream::iter(parts)))
        }
        Reply::Partial {
            announced,
            body,
            hang,
        } => {
            let first = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(body))]);
            let body = if hang {
                Body::from_stream(first.chain(futures_util::stream::pending()))
            } else {
                // The end comes after the data is sent, or hyper drops both.
                let end = futures_util::stream::once(tokio::time::sleep(Duration::from_millis(50)));
                Body::from_stream(first.chain(end.map(|()| Ok(Bytes::new()))))
            };
            let mut response = Response::new(body);
            let value = announced.into();
            response.headers_mut().insert("content-length", value);
            response
        }
    };
    fake.inner.lock().unwrap().requests[index].end = Some(Instant::now());
    response
}

// ---- the server ----

/// Short waits, so that the tests are fast, and long limits where a slow machine must not
/// matter.
pub fn fast_options() -> Options {
    let ms = Duration::from_millis;
    Options {
        limits: storage::Limits {
            probe_timeout: ms(5000),
            probe_interval: ms(100),
            write_stall: ms(5000),
            storage_retry: ms(100),
            reserve_bytes: 0,
        },
        arxiv: arxiv::Options {
            gap: ms(1),
            long_gap: ms(20),
            timeout: ms(10_000),
            ..arxiv::Options::default()
        },
        scholar_timeout: ms(10_000),
        download: download::Options {
            idle_timeout: ms(10_000),
            backoff: ms(10),
            limit_wait: ms(20),
            max_bytes: 1024 * 1024,
            allow_loopback: true,
            ..download::Options::default()
        },
        queue: queue::Options {
            progress_interval: ms(50),
            shutdown: ms(5000),
            ..queue::Options::default()
        },
        ..Options::default()
    }
}

/// The parts of a server that stay when it starts again.
pub struct App {
    pub addr: SocketAddr,
    pub fake: Fake,
    pub client: reqwest::Client,
    pub state: AppState,
    pub cookie: String,
    pub dir: Arc<tempfile::TempDir>,
    vars: HashMap<String, String>,
}

pub struct Setup {
    pub options: Options,
    pub vars: HashMap<String, String>,
    pub customize: Box<dyn FnOnce(&mut AppState)>,
}

impl Setup {
    pub fn var(&mut self, name: &str, value: &str) {
        self.vars.insert(name.to_owned(), value.to_owned());
    }
}

pub async fn start_app() -> App {
    App::start(|_| {}).await
}

pub async fn start_app_with(customize: impl FnOnce(&mut AppState) + 'static) -> App {
    App::start(|s| s.customize = Box::new(customize)).await
}

impl App {
    /// A server without a paper folder.
    pub async fn start(setup: impl FnOnce(&mut Setup)) -> Self {
        let fake = Fake::start().await;
        let dir = Arc::new(tempfile::tempdir().unwrap());
        std::fs::create_dir(dir.path().join("papers")).unwrap();
        std::fs::create_dir(dir.path().join("data")).unwrap();
        let mut vars = HashMap::new();
        for (name, value) in [
            ("PIDS_PASSWORD", PASSWORD.to_owned()),
            ("PIDS_DATA_DIR", path_text(dir.path().join("data"))),
            (
                "PIDS_ALLOWED_ROOTS",
                path_text(dir.path().canonicalize().unwrap()),
            ),
            ("PIDS_ARXIV_API_BASE", fake.url("")),
            ("PIDS_ARXIV_BASE", fake.url("")),
            ("PIDS_SERPAPI_BASE", fake.url("")),
            ("PIDS_ARXIV_DELAY_SECS", "0".to_owned()),
        ] {
            vars.insert(name.to_owned(), value);
        }
        Self::launch(fake, dir, vars, setup).await
    }

    /// A server with an initialized paper folder.
    pub async fn ready(setup: impl FnOnce(&mut Setup)) -> Self {
        let app = Self::start(setup).await;
        std::fs::write(app.papers().join(".pids-root"), "").unwrap();
        let path = path_text(app.papers());
        let (code, body) = app
            .send("PUT", "/api/settings", json!({"paper_path": path}))
            .await;
        assert_eq!((code, &body["paper_path"]), (200, &json!(path)));
        app
    }

    async fn launch(
        fake: Fake,
        dir: Arc<tempfile::TempDir>,
        vars: HashMap<String, String>,
        setup: impl FnOnce(&mut Setup),
    ) -> Self {
        let mut s = Setup {
            options: fast_options(),
            vars,
            customize: Box::new(|_| {}),
        };
        setup(&mut s);
        let config = Config::from_lookup(|k| s.vars.get(k).cloned()).unwrap();
        let db = Db::open(&dir.path().join("data/pids.db")).unwrap();
        let engine = tokio::runtime::Handle::current();
        let mut state = AppState::with_options(config, db, s.options, &engine).unwrap();
        (s.customize)(&mut state);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = api::router(state.clone()).into_make_service_with_connect_info::<SocketAddr>();
        let stop = state.shutdown.clone();
        tokio::spawn(async move {
            let server = axum::serve(listener, app);
            let server = server.with_graceful_shutdown(stop.cancelled_owned());
            server.await.unwrap();
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let mut app = Self {
            addr,
            fake,
            client,
            state,
            cookie: String::new(),
            dir,
            vars: s.vars,
        };
        app.cookie = app.login().await;
        app
    }

    /// Stops the server and starts it again on the same data.
    pub async fn restart(self, setup: impl FnOnce(&mut Setup)) -> Self {
        self.state.shutdown.cancel();
        self.state.queue.shutdown().await;
        let Self {
            fake, dir, vars, ..
        } = self;
        Self::launch(fake, dir, vars, setup).await
    }

    pub fn papers(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join("papers")
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// Returns the `Cookie` header value.
    pub async fn login(&self) -> String {
        let request = self.client.post(self.url("/api/login"));
        let request = request.json(&json!({ "password": PASSWORD }));
        let resp = request.send().await.unwrap();
        assert_eq!(resp.status(), 204);
        let set = resp.headers()["set-cookie"].to_str().unwrap().to_owned();
        set.split(';').next().unwrap().to_owned()
    }

    pub async fn get(&self, path: &str, cookie: &str) -> reqwest::Response {
        let request = self.client.get(self.url(path)).header("cookie", cookie);
        request.send().await.unwrap()
    }

    /// Any request with the session. The body of the answer is `null` when there is none.
    pub async fn send(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let request = self
            .client
            .request(method.parse().unwrap(), self.url(path))
            .header("cookie", &self.cookie);
        let request = if method == "GET" {
            request
        } else {
            request.json(&body)
        };
        let resp = request.send().await.unwrap();
        let code = resp.status().as_u16();
        let body = resp.bytes().await.unwrap();
        (code, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    /// A GET that must work.
    pub async fn read(&self, path: &str) -> Value {
        let (code, body) = self.send("GET", path, Value::Null).await;
        assert_eq!(code, 200, "{path}: {body}");
        body
    }

    /// A request that must fail: the status and the code.
    pub async fn refused(&self, method: &str, path: &str, body: Value) -> (u16, String) {
        let (code, body) = self.send(method, path, body).await;
        assert!(body["error"]["message"].is_string(), "{code} {body}");
        (code, body["error"]["code"].as_str().unwrap().to_owned())
    }

    /// Adds one item, and returns the id of its job.
    pub async fn add(&self, item: Value) -> String {
        let (code, body) = self
            .send("POST", "/api/jobs", json!({"items": [item]}))
            .await;
        assert_eq!(code, 201, "{body}");
        let id = body["created"][0]["id"].as_str();
        id.unwrap_or_else(|| panic!("no job: {body}")).to_owned()
    }

    pub async fn add_arxiv(&self, id: &str) -> String {
        self.add(json!({"source": "arxiv", "id": id})).await
    }

    /// A paper that is a link to the fake web host.
    pub async fn add_web(&self, path: &str) -> String {
        let url = self.fake.web(path);
        self.add(json!({"source": "web", "pdf_url": url, "title": "A web paper"}))
            .await
    }

    pub async fn job(&self, id: &str) -> Value {
        self.read(&format!("/api/jobs/{id}")).await
    }

    /// Waits until a job is as wanted.
    pub async fn wait(&self, id: &str, what: &str, ok: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let job = self.job(id).await;
            if ok(&job) {
                return job;
            }
            assert!(Instant::now() < end, "never {what}: {job}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub async fn wait_state(&self, id: &str, state: &str) -> Value {
        self.wait(id, state, |j| j["state"] == state).await
    }

    pub async fn wait_reason(&self, id: &str, reason: &str) -> Value {
        let ok = |j: &Value| j["state"] == "running" && j["wait_reason"] == reason;
        self.wait(id, reason, ok).await
    }

    /// Waits for a failed job and returns the code of its error.
    pub async fn wait_error(&self, id: &str) -> (String, Value) {
        let job = self.wait_state(id, "failed").await;
        let code = job["error"]["code"].as_str().unwrap().to_owned();
        (code, job)
    }

    /// Files in a folder of the data folder or the storage, in order.
    pub fn names(&self, folder: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.dir.path().join(folder)) else {
            return vec![];
        };
        let mut names: Vec<_> = entries
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

pub fn path_text(path: PathBuf) -> String {
    path.into_os_string().into_string().unwrap()
}

/// Asserts the body is the contract error `{"error":{"code","message"}}` and returns the code.
pub async fn error_code(resp: reqwest::Response) -> String {
    let ct = resp.headers()["content-type"].to_str().unwrap().to_owned();
    assert!(ct.starts_with("application/json"), "{ct}");
    let body: Value = resp.json().await.unwrap();
    let err = body["error"].as_object().expect("error object");
    assert_eq!(err.len(), 2, "{body}");
    assert!(err["message"].as_str().is_some_and(|m| !m.is_empty()));
    err["code"].as_str().unwrap().to_owned()
}
