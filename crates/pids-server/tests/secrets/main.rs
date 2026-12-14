//! No password, key or cookie reaches the log, the database or an answer.
//!
//! Its own test binary, because the log of a process can be set up only once.

#[allow(dead_code)]
#[path = "../it/support.rs"]
mod support;

use std::io;
use std::sync::{Arc, Mutex};

use serde_json::json;
use tracing_subscriber::EnvFilter;

use support::{App, PASSWORD, Reply, limited, ok, pdf, status};

const ENV_KEY: &str = "goodkeyfromtheenvironment";
const SAVED_KEY: &str = "goodkeysavedintheinterface";
const REFUSED_KEY: &str = "akeythatisrefused";
const LINK_SECRET: &str = "a-secret-in-a-link";

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn find(data: &[u8], text: &str) -> bool {
    data.windows(text.len()).any(|w| w == text.as_bytes())
}

/// Uses everything that handles a secret, with success and with failure. Returns all answers.
async fn use_the_server(app: &App) -> String {
    let mut answers = String::new();
    let mut send = async |method: &str, path: &str, body| {
        let (code, answer) = app.send(method, path, body).await;
        answers += &format!("{method} {path} {code} {answer}\n");
        code
    };
    assert_eq!(
        send("POST", "/api/login", json!({"password": [PASSWORD]})).await,
        400
    );
    let replies = [
        ok(json!({"organic_results": []}).to_string()),
        status(500),
        status(401),
        limited(None),
        ok(format!("nonsense {ENV_KEY} {SAVED_KEY}")),
        Reply::Never,
    ];
    for key in [ENV_KEY, SAVED_KEY] {
        if key == SAVED_KEY {
            let body = |k: &str| json!({ "key": k });
            let bad = send("PUT", "/api/scholar/key", body(REFUSED_KEY)).await;
            assert_eq!(bad, 400);
            let wrong = json!({"key": [SAVED_KEY]});
            assert_eq!(send("PUT", "/api/scholar/key", wrong).await, 400);
            // A file that cannot be replaced: the error is logged.
            let file = app.dir.path().join("data/serpapi_key");
            std::fs::create_dir(&file).unwrap();
            assert_eq!(send("PUT", "/api/scholar/key", body(key)).await, 500);
            std::fs::remove_dir(&file).unwrap();
            assert_eq!(send("PUT", "/api/scholar/key", body(key)).await, 200);
            // A file with two words is ignored, with a warning.
            let saved = std::fs::read(&file).unwrap();
            std::fs::write(&file, format!("{key} {key}")).unwrap();
            assert!(app.state.key_file.load().is_none());
            std::fs::write(&file, saved).unwrap();
        }
        for (i, reply) in replies.iter().enumerate() {
            app.fake.on("/search.json", [reply.clone()]);
            let path = format!("/api/scholar?q={i}{}", key.len());
            let code = send("GET", &path, json!(null)).await;
            assert_eq!(code == 200, i == 0);
        }
        send("GET", "/api/settings", json!(null)).await;
    }
    // Downloads that work and that fail. The link is part of the paper, not of the log.
    app.fake.on("/a.pdf", [ok(pdf("x"))]);
    app.fake.on("/b.pdf", [status(403)]);
    app.fake.on("/c.pdf", [status(500)]);
    for (path, state) in [
        ("/a.pdf", "done"),
        ("/b.pdf", "failed"),
        ("/c.pdf", "failed"),
    ] {
        let id = app.add_web(&format!("{path}?token={LINK_SECRET}")).await;
        app.wait_state(&id, state).await;
    }
    answers
}

#[tokio::test]
async fn secrets_stay_secret() {
    let log = Log::default();
    let out = log.clone();
    // The most that `RUST_LOG` can ask for.
    let filter = EnvFilter::new("trace,reqwest::connect=trace,hyper_util=trace,h2=trace");
    let subscriber = pids_server::logging::subscriber(filter, move || out.clone());
    tracing::subscriber::set_global_default(subscriber).unwrap();

    let app = App::ready(|s| {
        s.var("PIDS_SERPAPI_KEY", ENV_KEY);
        s.options.scholar_timeout = std::time::Duration::from_secs(1);
    })
    .await;
    let answers = use_the_server(&app).await;
    let cookie = app.cookie.split_once('=').unwrap().1.to_owned();
    app.state.queue.shutdown().await;

    let text = log.0.lock().unwrap().clone();
    for expected in [
        "/api/login",
        "cannot save the key",
        "has no valid key",
        "job failed",
    ] {
        assert!(find(&text, expected), "no {expected:?} in the log");
    }
    let lines = String::from_utf8_lossy(&text);
    let secrets = [PASSWORD, ENV_KEY, SAVED_KEY, REFUSED_KEY, &cookie];
    for secret in secrets.iter().chain(&[LINK_SECRET]) {
        let line = lines.lines().find(|l| l.contains(secret));
        assert!(line.is_none(), "{secret:?} is in the log: {line:?}");
        assert!(!answers.contains(secret), "{secret:?} is in an answer");
    }
    let mut found_paper = false;
    for file in ["pids.db", "pids.db-wal"] {
        let data = std::fs::read(app.dir.path().join("data").join(file)).unwrap_or_default();
        found_paper |= find(&data, "A web paper");
        for secret in secrets {
            assert!(!find(&data, secret), "{secret:?} in {file}");
        }
    }
    assert!(found_paper);
    // The sources got the key, and nothing else did.
    for request in app.fake.requests() {
        let has_key = request.url.contains("api_key=");
        assert_eq!(has_key, request.url.contains(".json?"), "{}", request.url);
    }
}
