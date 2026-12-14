//! The event stream.

use std::time::Duration;

use serde_json::{Value, json};

use crate::support::{App, Reply, ok, pdf, start_app};

struct Stream {
    response: reqwest::Response,
    buffer: String,
}

impl Stream {
    async fn open(app: &App) -> Self {
        let response = app.get("/api/events", &app.cookie).await;
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        assert_eq!(response.headers()["cache-control"], "no-store");
        Self {
            response,
            buffer: String::new(),
        }
    }

    /// The next event, or `None` at the end.
    async fn next(&mut self) -> Option<(String, Value)> {
        loop {
            if let Some((event, rest)) = self.buffer.split_once("\n\n") {
                let (name, data) = event.split_once('\n').unwrap();
                let name = name.strip_prefix("event: ").unwrap().to_owned();
                let data = serde_json::from_str(data.strip_prefix("data: ").unwrap()).unwrap();
                self.buffer = rest.to_owned();
                return Some((name, data));
            }
            let chunk = tokio::time::timeout(Duration::from_secs(30), self.response.chunk());
            match chunk.await.expect("no event") {
                Ok(Some(chunk)) => self.buffer += std::str::from_utf8(&chunk).unwrap(),
                _ => return None,
            }
        }
    }

    /// The next event with this name that is as wanted.
    async fn until(&mut self, name: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        loop {
            let (found, data) = self.next().await.expect("the stream ended");
            if found == name && wanted(&data) {
                return data;
            }
        }
    }
}

#[tokio::test]
async fn a_stream_follows_a_job() {
    let app = App::ready(|_| {}).await;
    let first = app.add_arxiv("1706.03762").await;
    app.wait_state(&first, "done").await;

    let mut events = Stream::open(&app).await;
    let (name, snapshot) = events.next().await.unwrap();
    assert_eq!(name, "snapshot");
    assert_eq!(snapshot["jobs"][0]["id"], json!(first));
    assert_eq!(snapshot["jobs"][0]["paper"]["abstract"], Value::Null);
    assert_eq!(snapshot["storage"]["state"], "ok");
    assert_eq!(
        snapshot["queue"],
        json!({"paused": false, "next_start_at": null})
    );

    let hang = Reply::Partial {
        announced: 5000,
        body: pdf("x")[..2000].to_vec(),
        hang: true,
    };
    app.fake.on("/a", [hang, ok(pdf("x"))]);
    let id = app.add_web("/a").await;
    let mine = |state: &'static str| {
        let id = id.clone();
        move |j: &Value| j["id"] == json!(id) && j["state"] == state
    };
    events.until("job", mine("queued")).await;
    let running = mine("running");
    let job = events
        .until("job", |j| running(j) && j["done_bytes"] == 2000)
        .await;
    assert_eq!(job["total_bytes"], 5000);
    app.send("POST", "/api/queue/pause", json!({})).await;
    events.until("queue", |q| q["paused"] == true).await;
    app.send("POST", &format!("/api/jobs/{id}/cancel"), json!({}))
        .await;
    events.until("job", mine("cancelled")).await;
    app.send("DELETE", &format!("/api/jobs/{id}"), json!({}))
        .await;
    events
        .until("job_removed", |e| *e == json!({"id": id}))
        .await;
    std::fs::remove_file(app.papers().join(".pids-root")).unwrap();
    events
        .until("storage", |s| s["state"] == "not_initialized")
        .await;
}

#[tokio::test]
async fn pings_and_the_end_of_a_stream() {
    let app = App::start(|s| {
        s.customize = Box::new(|state| state.ping_interval = Duration::from_millis(50));
    })
    .await;
    let mut events = Stream::open(&app).await;
    assert_eq!(events.next().await.unwrap().0, "snapshot");
    assert_eq!(events.until("ping", |_| true).await, json!({}));
    let (code, _) = app.send("POST", "/api/logout", json!({})).await;
    assert_eq!(code, 204);
    while events.next().await.is_some() {}

    let app = start_app().await;
    let mut events = Stream::open(&app).await;
    app.state.shutdown.cancel();
    while events.next().await.is_some() {}
}
