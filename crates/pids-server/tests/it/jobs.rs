//! Jobs over the API, from the batch that creates them to the files on the storage.

use std::time::{Duration, Instant};

use pids_server::names;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::support::{
    App, Fake, Reply, error_code, limited, ok, path_text, pdf, redirect, start_app, status,
};

const ATTENTION: &str = "Vaswani 2017 - Attention Is All You Need [1706.03762v7]";

async fn ready() -> App {
    App::ready(|_| {}).await
}

#[tokio::test]
async fn an_arxiv_paper_from_the_api_to_the_folder() {
    let app = ready().await;
    let id = app.add_arxiv("1706.03762").await;
    let job = app.wait_state(&id, "done").await;

    let content = pdf("/pdf/1706.03762v7");
    let hash = hex::encode(Sha256::digest(&content));
    // The wrong `sha256:` ETag of arXiv does not matter.
    assert_eq!(
        (&job["verified"], &job["sha256"]),
        (&json!("size"), &json!(hash))
    );
    assert_eq!(job["total_bytes"], content.len());
    assert_eq!(job["done_bytes"], content.len());
    assert_eq!(
        (&job["attempts"], &job["speed_bps"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(
        (&job["error"], &job["wait_reason"]),
        (&Value::Null, &Value::Null)
    );
    for time in ["created_at", "started_at", "finished_at"] {
        assert!(job[time].as_str().unwrap().ends_with('Z'), "{time}");
    }
    assert_eq!(job["paper"]["abstract"], "An abstract.");
    let path = app.papers().join("2017").join(format!("{ATTENTION}.pdf"));
    assert_eq!(job["path"], json!(path_text(path.clone())));
    assert_eq!(std::fs::read(&path).unwrap(), content);
    let saved: Value =
        serde_json::from_slice(&std::fs::read(path.with_extension("json")).unwrap()).unwrap();
    assert_eq!(saved, job["paper"]);
    let bib = std::fs::read_to_string(path.with_extension("bib")).unwrap();
    assert!(bib.starts_with("@misc{vaswani2017attention,\n"), "{bib}");
    assert_eq!(
        app.names("papers/2017"),
        ["bib", "json", "pdf"].map(|e| format!("{ATTENTION}.{e}"))
    );
    // Nothing temporary is left.
    assert!(app.names("papers/.pids").is_empty() && app.names("data/tmp").is_empty());

    // Lists have no abstract.
    let list = app.read("/api/jobs").await;
    assert_eq!(list["jobs"][0]["id"], json!(id));
    assert_eq!(list["jobs"][0]["paper"]["abstract"], Value::Null);
    let agent = app.fake.requests_to("/pdf/1706.03762v7")[0].headers["user-agent"].clone();
    assert!(agent.to_str().unwrap().starts_with("PIDS/"));
}

#[tokio::test]
async fn a_batch_creates_and_skips() {
    let app = ready().await;
    let (code, _) = app.send("POST", "/api/queue/pause", json!({})).await;
    assert_eq!(code, 200);
    let web = app.fake.web("/a%20b_c.pdf");
    let items = json!([
        {"source": "arxiv", "id": "1706.03762"},
        {"source": "arxiv", "id": "2401.99999"},
        {"source": "web", "pdf_url": format!("{web}#page=2"), "title": " A\n title ",
         "authors": ["Ada Lovelace", ""], "year": 1843, "doi": "10.1/x",
         "page_url": "javascript:alert(1)"},
        {"source": "web", "pdf_url": web, "title": null, "page_url": "https://example.org/"},
        {"source": "web", "pdf_url": "https://arxiv.org/pdf/1706.03762v7.pdf", "title": "x"},
        {"source": "arxiv", "id": "not an id"},
        {"source": "web", "pdf_url": "ftp://example.org/a.pdf"},
        {"source": "web", "pdf_url": "https://u:p@example.org/a.pdf"},
        {"source": "web", "pdf_url": "http://10.0.0.1/a.pdf"},
        {"source": "scholar"},
        5,
        {"source": "arxiv", "id": "1810.04805v1"},
    ]);
    let (code, body) = app.send("POST", "/api/jobs", json!({"items": items})).await;
    assert_eq!(code, 201, "{body}");
    let created = body["created"].as_array().unwrap();
    let keys: Vec<&Value> = created.iter().map(|j| &j["paper"]["key"]).collect();
    let web_key = created[1]["paper"]["key"].as_str().unwrap();
    assert_eq!(keys, ["arxiv:1706.03762v7", web_key, "arxiv:1810.04805v1"]);
    let hash = hex::encode(Sha256::digest(&web));
    assert_eq!(web_key, format!("web:{}", &hash[..16]));
    let paper = &created[1]["paper"];
    assert_eq!(
        *paper,
        json!({
            "key": web_key, "source": "web", "arxiv_id": null, "version": null,
            "title": "A title", "authors": ["Ada Lovelace"], "abstract": null,
            "published": null, "updated": null, "year": 1843, "primary_category": null,
            "categories": [], "doi": "10.1/x", "journal_ref": null, "comment": null,
            "page_url": null, "pdf_url": web
        })
    );
    let skipped: Vec<(u64, &str)> = body["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["index"].as_u64().unwrap(), s["code"].as_str().unwrap()))
        .collect();
    assert_eq!(
        skipped,
        [
            (1, "paper_not_found"),
            (3, "duplicate_job"),
            (4, "duplicate_job"),
            (5, "invalid_request"),
            (6, "invalid_request"),
            (7, "invalid_request"),
            (8, "invalid_request"),
            (9, "invalid_request"),
            (10, "invalid_request"),
        ]
    );
    assert_eq!(body["skipped"][0]["job_id"], Value::Null);
    assert_eq!(body["skipped"][1]["job_id"], created[1]["id"]);
    // One question for all ids. The next batch finds the job of the first one.
    assert_eq!(app.fake.requests().len(), 1);
    let again = json!({"items": [{"source": "arxiv", "id": "1706.03762v7"}]});
    let (code, body) = app.send("POST", "/api/jobs", again).await;
    assert_eq!((code, &body["created"]), (201, &json!([])));
    assert_eq!(body["skipped"][0]["job_id"], created[0]["id"]);
    assert_eq!(app.fake.requests().len(), 1);
    // Newest first.
    let list = app.read("/api/jobs").await;
    assert_eq!(list["jobs"][0]["id"], created[2]["id"]);
}

#[tokio::test]
async fn bad_ids_do_not_spoil_a_batch() {
    let app = ready().await;
    app.send("POST", "/api/queue/pause", json!({})).await;
    let ids = [
        "1706.03762v1",
        "1706.03762",
        "foo-bar/0101001v2",
        "1810.04805",
        "bar-foo/0101001",
        "cond-mat/0011267",
    ];
    let items: Vec<Value> = ids
        .iter()
        .map(|id| json!({"source": "arxiv", "id": id}))
        .collect();
    let (code, body) = app.send("POST", "/api/jobs", json!({"items": items})).await;
    assert_eq!(code, 201);
    let keys: Vec<&str> = body["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|j| j["paper"]["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "arxiv:1706.03762v1",
            "arxiv:1706.03762v7",
            "arxiv:1810.04805v2",
            "arxiv:cond-mat/0011267v1"
        ]
    );
    let skipped = body["skipped"].as_array().unwrap();
    let skipped: Vec<_> = skipped.iter().map(|s| (&s["index"], &s["code"])).collect();
    let code = &json!("paper_not_found");
    assert_eq!(skipped, [(&json!(2), code), (&json!(4), code)]);
    assert_eq!(app.fake.requests().len(), 3);

    // 100 at once, with two that arXiv refuses and many that it does not know.
    let mut items: Vec<Value> = (0..97)
        .map(|n| json!({"source": "arxiv", "id": format!("2401.{n:05}")}))
        .collect();
    for id in ["foo-bar/0202002", "bar-foo/0202002v1", "1706.03762v3"] {
        items.insert(items.len() / 2, json!({"source": "arxiv", "id": id}));
    }
    let (code, body) = app.send("POST", "/api/jobs", json!({"items": items})).await;
    assert_eq!(code, 201, "{body}");
    assert_eq!(body["created"][0]["paper"]["key"], "arxiv:1706.03762v3");
    assert_eq!(body["skipped"].as_array().unwrap().len(), 99);
    assert_eq!(app.fake.requests().len(), 6);

    // Too many of them: an error, and an end.
    let items: Vec<Value> = (0..50)
        .map(|n| json!({"source": "arxiv", "id": format!("foo-bar/03030{n:02}")}))
        .collect();
    let refused = app.refused("POST", "/api/jobs", json!({"items": items}));
    assert_eq!(refused.await, (502, "source_unavailable".to_owned()));
    assert_eq!(app.fake.requests().len(), 16);
}

#[tokio::test]
async fn batches_that_create_nothing() {
    let app = start_app().await;
    let item = json!({"source": "arxiv", "id": "1706.03762"});
    let one = json!({"items": [item]});
    let refused = app.refused("POST", "/api/jobs", one.clone()).await;
    assert_eq!(refused, (409, "not_initialized".to_owned()));
    assert!(app.fake.requests().is_empty());

    let app = ready().await;
    for bad in [
        json!({"items": []}),
        json!({"items": vec![&item; 101]}),
        json!({"items": item}),
        json!({}),
    ] {
        let refused = app.refused("POST", "/api/jobs", bad).await;
        assert_eq!(refused, (400, "invalid_request".to_owned()));
    }
    // arXiv is down: also the web paper is not created.
    app.fake.on("/api/query", [status(500)]);
    let web = json!({"source": "web", "pdf_url": app.fake.web("/a.pdf"), "title": "x"});
    let both = json!({"items": [web, item]});
    let refused = app.refused("POST", "/api/jobs", both).await;
    assert_eq!(refused, (502, "source_unavailable".to_owned()));
    app.fake.on("/api/query", [limited(None)]);
    let refused = app.refused("POST", "/api/jobs", one).await;
    assert_eq!(refused, (503, "source_rate_limited".to_owned()));
    assert_eq!(app.read("/api/jobs").await, json!({"jobs": []}));
}

#[tokio::test]
async fn web_papers() {
    let app = ready().await;
    // No length: only the marks can be checked. Junk around the marks is common.
    let content = [&b"junk\n"[..], &pdf("chunked"), b"\0\0junk\n"].concat();
    app.fake.on("/a.pdf", [Reply::Chunked(content.clone())]);
    let job = app.add_web("/a.pdf").await;
    let job = app.wait_state(&job, "done").await;
    assert_eq!(job["verified"], "format");
    assert_eq!(job["total_bytes"], content.len());
    let path = job["path"].as_str().unwrap();
    assert!(
        path.contains("/undated/A web paper [") && path.ends_with("].pdf"),
        "{path}"
    );
    assert_eq!(std::fs::read(path).unwrap(), content);

    // Redirects, also relative ones.
    app.fake.on("/r1", [redirect("/r2?x=1")]);
    app.fake.on("/r2", [redirect(&app.fake.web("/real.pdf"))]);
    app.fake.on("/real.pdf", [ok(pdf("real"))]);
    let id = app.add_web("/r1").await;
    assert_eq!(app.wait_state(&id, "done").await["verified"], "size");
}

#[tokio::test]
async fn redirects_to_private_addresses_are_refused() {
    let app = ready().await;
    let targets = [
        "http://10.0.0.1/a.pdf",
        "http://169.254.169.254/latest/meta-data",
        "http://[::ffff:192.168.0.1]/",
        "file:///etc/passwd",
        "https://user:pw@example.org/a.pdf",
    ];
    for (i, to) in targets.iter().enumerate() {
        let path = format!("/r{i}");
        app.fake.on(&path, [redirect(to)]);
        let id = app.add_web(&path).await;
        let (code, job) = app.wait_error(&id).await;
        assert_eq!(code, "forbidden_address", "{to}");
        assert_eq!(job["attempts"], 1);
    }
    app.fake.on("/loop", [redirect("/loop")]);
    let id = app.add_web("/loop").await;
    assert_eq!(app.wait_error(&id).await.0, "source_unavailable");
    // arXiv may not send us anywhere else, also not to a public server.
    app.fake
        .on("/pdf/1706.03762v7", [redirect("http://1.1.1.1/a.pdf")]);
    let id = app.add_arxiv("1706.03762").await;
    assert_eq!(app.wait_error(&id).await.0, "forbidden_address");
}

#[tokio::test]
async fn this_computer_is_not_the_internet() {
    // As in real use: without the exception for the tests.
    let app = App::ready(|s| s.options.download.allow_loopback = false).await;
    let item = |host: &str| {
        let url = format!("http://{host}:{}/a.pdf", app.fake.addr.port());
        json!({"source": "web", "pdf_url": url, "title": "x"})
    };
    let items = json!({"items": [item("127.0.0.1"), item("localhost")]});
    let (_, body) = app.send("POST", "/api/jobs", items).await;
    assert_eq!(body["skipped"][0]["code"], "invalid_request");
    // What a name belongs to is known only at the download.
    let id = body["created"][0]["id"].as_str().unwrap();
    assert_eq!(app.wait_error(id).await.0, "forbidden_address");
    assert!(app.fake.requests().is_empty());
}

#[tokio::test]
async fn files_that_are_refused() {
    let app = ready().await;
    let big = pdf(&"x".repeat(1024 * 1024));
    let cut = Reply::Partial {
        announced: 10_000,
        body: pdf("cut")[..3000].to_vec(),
        hang: false,
    };
    let unfinished = pdf("x")[..4000].to_vec();
    let web_page = format!("<html>{}</html>", "x".repeat(5000));
    for (name, reply, code, attempts) in [
        ("short", ok("<html>log in</html>"), "not_a_pdf", 1),
        ("page", ok(web_page), "not_a_pdf", 1),
        ("empty", ok(""), "not_a_pdf", 1),
        ("big", ok(big.clone()), "too_large", 1),
        ("big2", Reply::Chunked(big), "too_large", 1),
        ("cut", cut, "incomplete", 2),
        ("end", ok(unfinished.clone()), "incomplete", 2),
        ("end2", Reply::Chunked(unfinished), "incomplete", 2),
        ("404", status(404), "paper_not_found", 1),
        ("403", status(403), "source_unavailable", 1),
        ("500", status(500), "source_unavailable", 4),
    ] {
        let path = format!("/{name}");
        app.fake.on(&path, [reply]);
        let id = app.add_web(&path).await;
        let (found, job) = app.wait_error(&id).await;
        assert_eq!(
            (&*found, &job["attempts"]),
            (code, &json!(attempts)),
            "{name}"
        );
        assert!(!job["error"]["message"].as_str().unwrap().contains("http"));
        assert_eq!(app.fake.requests_to(&path).len(), attempts, "{name}");
    }
    assert!(app.names("papers/undated").is_empty() && app.names("data/tmp").is_empty());
}

#[tokio::test]
async fn downloads_that_work_after_a_while() {
    let app = App::ready(|s| s.options.download.idle_timeout = Duration::from_secs(1)).await;
    let good = || ok(pdf("good"));
    let stalled = Reply::Partial {
        announced: 5000,
        body: pdf("x")[..2000].to_vec(),
        hang: true,
    };
    let cut = ok(pdf("x")[..2000].to_vec());
    for (path, replies) in [
        ("/a", vec![cut, good()]),
        ("/b", vec![status(502), stalled, status(500), good()]),
        (
            "/c",
            vec![limited(None), limited(None), limited(None), good()],
        ),
    ] {
        let attempts = replies.len();
        app.fake.on(path, replies);
        let id = app.add_web(path).await;
        let job = app.wait_state(&id, "done").await;
        assert_eq!(job["attempts"], attempts, "{path}");
    }
}

#[tokio::test]
async fn retry_after_is_respected() {
    let app = ready().await;
    let busy = Reply::Full(503, vec![("retry-after", "2".to_owned())], vec![]);
    app.fake.on("/pdf/1706.03762v7", [busy, ok(pdf("x"))]);
    let id = app.add_arxiv("1706.03762").await;
    app.wait_reason(&id, "source_rate_limited").await;
    app.wait_state(&id, "done").await;
    let requests = app.fake.requests_to("/pdf/1706.03762v7");
    assert!(requests[1].start - requests[0].start >= Duration::from_secs(2));
}

#[tokio::test]
async fn a_busy_web_server_does_not_hold_the_queue() {
    let app = App::ready(|s| {
        s.options.download.limit_wait = Duration::from_millis(100);
        s.options.download.web_wait_max = Duration::from_millis(500);
    })
    .await;
    app.fake.on("/short", [limited(None)]);
    app.fake.on("/long", [limited(Some(86_400))]);
    // 100 ms and 200 ms fit, 400 ms more do not. A day does not fit at all.
    for (path, requests) in [("/short", 3), ("/long", 1)] {
        let id = app.add_web(path).await;
        let (code, _) = app.wait_error(&id).await;
        assert_eq!(code, "source_unavailable");
        assert_eq!(app.fake.requests_to(path).len(), requests, "{path}");
    }
    // arXiv is not a stranger: its papers wait longer.
    let path = "/pdf/1706.03762v7";
    let replies = [limited(None), limited(None), limited(None), ok(pdf("x"))];
    app.fake.on(path, replies);
    let id = app.add_arxiv("1706.03762").await;
    app.wait_state(&id, "done").await;
}

#[tokio::test]
async fn every_request_to_arxiv_keeps_the_distance() {
    let delay = Duration::from_secs(1);
    let app = App::ready(|s| s.var("PIDS_ARXIV_DELAY_SECS", "1")).await;
    // A paper of arXiv, a web link that leads there in two steps, and a link to a file
    // of arXiv that is not known as a paper.
    let to = |path: &str| redirect(&app.fake.url(path));
    app.fake.on("/r", [to("/pdf/a")]);
    app.fake.on("/pdf/a", [to("/pdf/b")]);
    let first = app.add_arxiv("1706.03762").await;
    let second = app.add_web("/r").await;
    let third = app.fake.url("/pdf/c");
    let third = app
        .add(json!({"source": "web", "pdf_url": third, "title": "x"}))
        .await;
    for id in [first, second, third] {
        app.wait_state(&id, "done").await;
    }
    let mut requests = app.fake.requests();
    requests.retain(|r| r.url.starts_with("/pdf/"));
    let urls: Vec<&str> = requests.iter().map(|r| &*r.url).collect();
    assert_eq!(urls, ["/pdf/1706.03762v7", "/pdf/a", "/pdf/b", "/pdf/c"]);
    for pair in requests.windows(2) {
        let between = pair[1].start - pair[0].start;
        assert!(between >= delay, "{between:?} before {}", pair[1].url);
    }
}

#[tokio::test]
async fn a_pause_of_arxiv_counts_after_a_cancel() {
    let app = ready().await;
    let path = "/pdf/1706.03762v7";
    app.fake.on(path, [limited(Some(3)), ok(pdf("x"))]);
    let a = app.add_arxiv("1706.03762").await;
    app.wait_reason(&a, "source_rate_limited").await;
    let cancel = format!("/api/jobs/{a}/cancel");
    assert_eq!(app.send("POST", &cancel, json!({})).await.0, 200);
    let b = app.add_arxiv("1810.04805").await;
    let c = app.add_web("/r").await;
    app.fake
        .on("/r", [redirect(&app.fake.url("/pdf/1706.03762v1"))]);
    for id in [&b, &c] {
        app.wait_state(id, "done").await;
    }
    let first = app.fake.requests_to(path)[0].end.unwrap();
    let next = app.fake.requests_to("/pdf/1810.04805v2")[0].start;
    assert!(next - first >= Duration::from_secs(3), "{:?}", next - first);

    // A web paper does not wait for arXiv longer than for others.
    app.fake
        .on("/pdf/cond-mat/0011267v1", [limited(Some(7200))]);
    let d = app.add_arxiv("cond-mat/0011267").await;
    app.wait_reason(&d, "source_rate_limited").await;
    app.send("POST", &format!("/api/jobs/{d}/cancel"), json!({}))
        .await;
    app.fake.on("/s", [redirect(&app.fake.url("/pdf/z"))]);
    let e = app.add_web("/s").await;
    assert_eq!(app.wait_error(&e).await.0, "source_unavailable");
    assert!(app.fake.requests_to("/pdf/z").is_empty());
}

#[tokio::test]
async fn no_download_when_the_storage_is_full() {
    let app = App::ready(|s| s.options.limits.reserve_bytes = u64::MAX).await;
    assert_eq!(app.read("/api/storage").await["state"], "ok");
    let id = app.add_arxiv("1706.03762").await;
    let (code, job) = app.wait_error(&id).await;
    assert_eq!(
        (&*code, &job["attempts"]),
        ("insufficient_space", &json!(0))
    );
    assert!(app.fake.requests_to("/pdf/1706.03762v7").is_empty());
}

#[tokio::test]
async fn a_server_that_is_not_there() {
    let app = ready().await;
    let gone = Fake::start().await.addr.port();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    assert_ne!(gone, port);
    let url = format!("http://127.0.0.1:{port}/a.pdf?token=secret");
    let id = app
        .add(json!({"source": "web", "pdf_url": url, "title": "x"}))
        .await;
    let (code, job) = app.wait_error(&id).await;
    assert_eq!(
        (&*code, &job["attempts"]),
        ("source_unavailable", &json!(4))
    );
    assert_eq!(job["error"]["message"], "Could not reach the source.");
}

#[tokio::test]
async fn cancel_and_retry() {
    let app = ready().await;
    let hang = Reply::Partial {
        announced: 5000,
        body: pdf("x")[..2000].to_vec(),
        hang: true,
    };
    app.fake.on("/a", [hang, ok(pdf("x"))]);
    let a = app.add_web("/a").await;
    let b = app.add_web("/b").await;
    let job = app
        .wait(&a, "downloading", |j| j["done_bytes"] == 2000)
        .await;
    assert_eq!(
        (&job["state"], &job["total_bytes"]),
        (&json!("running"), &json!(5000))
    );
    assert_eq!(app.names("data/tmp"), [format!("{a}.pdf")]);
    let refused = app
        .refused("DELETE", &format!("/api/jobs/{a}"), json!({}))
        .await;
    assert_eq!(refused, (409, "invalid_state".to_owned()));
    let no_pdf = app
        .refused("GET", &format!("/api/jobs/{a}/pdf"), Value::Null)
        .await;
    assert_eq!(no_pdf, (409, "invalid_state".to_owned()));

    // The queued one first, then the running one.
    for id in [&b, &a] {
        let start = Instant::now();
        let path = format!("/api/jobs/{id}/cancel");
        let (code, job) = app.send("POST", &path, json!({})).await;
        assert_eq!((code, &job["state"]), (200, &json!("cancelled")));
        assert!(start.elapsed() < Duration::from_secs(5));
        let again = app.refused("POST", &path, json!({})).await;
        assert_eq!(again, (409, "invalid_state".to_owned()));
    }
    // A cancelled job lets the paper in again, but then it cannot come back itself.
    let a2 = app.add_web("/a").await;
    app.wait_state(&a2, "done").await;
    assert!(app.names("data/tmp").is_empty());
    let retry = format!("/api/jobs/{a}/retry");
    let refused = app.refused("POST", &retry, json!({})).await;
    assert_eq!(refused, (409, "invalid_state".to_owned()));
    let (code, _) = app
        .send("DELETE", &format!("/api/jobs/{a2}"), json!({}))
        .await;
    assert_eq!(code, 204);
    let gone = app
        .refused("GET", &format!("/api/jobs/{a2}"), Value::Null)
        .await;
    assert_eq!(gone, (404, "not_found".to_owned()));
    // The files stayed. The retry finds them, with the same content.
    assert_eq!(app.names("papers/undated").len(), 3);
    let (code, job) = app.send("POST", &retry, json!({})).await;
    assert_eq!((code, &job["attempts"]), (200, &json!(0)));
    app.wait_state(&a, "done").await;
    assert_eq!(app.names("papers/undated").len(), 3);
    for (method, path) in [
        ("POST", "/api/jobs/nothing/cancel"),
        ("POST", "/api/jobs/nothing/retry"),
        ("DELETE", "/api/jobs/nothing"),
    ] {
        let refused = app.refused(method, path, json!({})).await;
        assert_eq!(refused, (404, "not_found".to_owned()));
    }
}

#[tokio::test]
async fn arxiv_pdfs_keep_their_distance() {
    let app = App::ready(|s| s.var("PIDS_ARXIV_DELAY_SECS", "2")).await;
    let a = app.add_arxiv("1706.03762").await;
    app.wait_state(&a, "done").await;
    let b = app.add_arxiv("1810.04805").await;
    let c = app.add_web("/c").await;
    app.fake.on("/c", [ok(pdf("c"))]);
    // The first one started at once, the next one waits in the queue.
    let queue = loop {
        let mut events = app.state.queue.status();
        if events.next_start_at.is_some() {
            break events.next_start_at.take().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    assert!(queue.ends_with('Z'), "{queue}");
    assert_eq!(app.job(&b).await["state"], "queued");
    app.wait_state(&b, "done").await;
    app.wait_state(&c, "done").await;
    let pdfs: Vec<_> = app
        .fake
        .requests()
        .into_iter()
        .filter(|r| r.url.starts_with("/pdf/"))
        .collect();
    let between = pdfs[1].start - pdfs[0].start;
    assert!(between >= Duration::from_secs(2), "{between:?}");

    // Cancelled while it waits: the next paper starts at once.
    let d = app.add_arxiv("cond-mat/0011267").await;
    app.fake.on("/e", [ok(pdf("e"))]);
    let e = app.add_web("/e").await;
    let (code, _) = app
        .send("POST", &format!("/api/jobs/{d}/cancel"), json!({}))
        .await;
    assert_eq!(code, 200);
    app.wait_state(&e, "done").await;
    assert_eq!(app.state.queue.status().next_start_at, None);
    assert!(app.fake.requests_to("/pdf/cond-mat/0011267v1").is_empty());
}

#[tokio::test]
async fn a_pause_survives_a_restart() {
    let app = ready().await;
    let pause = app.send("POST", "/api/queue/pause", json!({})).await;
    assert_eq!(pause, (200, json!({"paused": true, "next_start_at": null})));
    app.fake.on("/a", [ok(pdf("x"))]);
    let id = app.add_web("/a").await;
    let app = app.restart(|_| {}).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(app.job(&id).await["state"], "queued");
    assert!(app.fake.requests().is_empty());
    let resume = app.send("POST", "/api/queue/resume", json!({})).await;
    assert_eq!(
        resume,
        (200, json!({"paused": false, "next_start_at": null}))
    );
    app.wait_state(&id, "done").await;
}

#[tokio::test]
async fn the_pdf_is_served_with_ranges() {
    let app = ready().await;
    // Longer than one part of the stream.
    let content = pdf(&"0123456789".repeat(70_000));
    app.fake.on("/a", [ok(content.clone())]);
    let id = app.add_web("/a").await;
    let path = app.wait_state(&id, "done").await["path"].clone();
    let url = format!("/api/jobs/{id}/pdf");
    let resp = app.get(&url, &app.cookie).await;
    assert_eq!(resp.status(), 200);
    let header = |name: &str| resp.headers()[name].to_str().unwrap().to_owned();
    assert_eq!(header("content-type"), "application/pdf");
    assert_eq!(header("accept-ranges"), "bytes");
    assert_eq!(header("content-length"), content.len().to_string());
    assert!(header("content-disposition").starts_with("inline; filename*=UTF-8''A%20web"));
    assert!(header("content-security-policy").contains("default-src 'self'"));
    assert_eq!(resp.bytes().await.unwrap(), content);

    let size = content.len();
    for (range, code, start, end) in [
        ("bytes=0-99", 206, 0, 100),
        ("bytes=600000-", 206, 600_000, size),
        ("bytes=-50", 206, size - 50, size),
        ("bytes=0-1,5-6", 200, 0, size),
    ] {
        let request = app.client.get(app.url(&url)).header("range", range);
        let resp = request.header("cookie", &app.cookie).send().await.unwrap();
        assert_eq!(resp.status(), code, "{range}");
        if code == 206 {
            let want = format!("bytes {start}-{}/{size}", end - 1);
            assert_eq!(resp.headers()["content-range"], want);
        }
        assert_eq!(resp.bytes().await.unwrap(), content[start..end], "{range}");
    }
    let request = app
        .client
        .get(app.url(&url))
        .header("range", "bytes=9999999-");
    let resp = request.header("cookie", &app.cookie).send().await.unwrap();
    assert_eq!(resp.status(), 416);
    assert_eq!(resp.headers()["content-range"], format!("bytes */{size}"));

    // A link in its place is not followed, and a missing file is a 404.
    let path = path.as_str().unwrap();
    std::fs::remove_file(path).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", path).unwrap();
    let resp = app.get(&url, &app.cookie).await;
    assert_eq!(resp.status(), 404);
    assert_eq!(error_code(resp).await, "not_found");
    std::fs::remove_file(app.papers().join(".pids-root")).unwrap();
    let resp = app.get(&url, &app.cookie).await;
    assert_eq!(resp.status(), 503);
    assert_eq!(error_code(resp).await, "storage_unavailable");
}

#[tokio::test]
async fn bibtex_of_jobs_can_be_imported_again() {
    let app = ready().await;
    let a = app.add_arxiv("1706.03762").await;
    app.fake.on("/b.pdf", [ok(pdf("b"))]);
    let url = app.fake.web("/b.pdf");
    let b = app
        .add(
            json!({"source": "web", "pdf_url": url, "title": "50% of $x^2$ & {more}",
            "authors": ["Müller, Jörg"], "year": 2020}),
        )
        .await;
    app.fake.on("/c.pdf", [status(404)]);
    let c = app.add_web("/c.pdf").await;
    app.wait_state(&a, "done").await;
    app.wait_state(&b, "done").await;
    app.wait_state(&c, "failed").await;
    let resp = app.get("/api/bibtex", &app.cookie).await;
    assert_eq!(resp.headers()["content-type"], "text/plain; charset=utf-8");
    let text = resp.text().await.unwrap();
    assert!(text.find("vaswani2017attention").unwrap() < text.find("muller202050").unwrap());
    let (_, body) = app.send("POST", "/api/import", json!({"text": text})).await;
    let entries = body["entries"].as_array().unwrap();
    assert_eq!((entries.len(), &body["ignored"]), (2, &json!(0)));
    assert_eq!(entries[0]["arxiv_id"], "1706.03762");
    assert_eq!(entries[1]["title"], "50% of $x^2$ & {more}");
    assert_eq!(entries[1]["authors"], json!(["Müller, Jörg"]));
    assert_eq!(entries[1]["pdf_url"], json!(url));

    // Chosen jobs, in any state.
    let path = format!("/api/bibtex?id={c},{a},unknown");
    let text = app.get(&path, &app.cookie).await.text().await.unwrap();
    assert_eq!(text.matches("@misc{").count(), 2);
    assert!(text.contains("A web paper") && !text.contains("muller"));
}

#[tokio::test]
async fn hostile_titles_stay_in_the_folder() {
    let app = ready().await;
    let titles = [
        "../../../../etc/cron.d/x",
        "\u{0}.\u{202e}/..",
        &"é/".repeat(400),
    ];
    for (i, title) in titles.iter().enumerate() {
        let path = format!("/{i}.pdf");
        app.fake.on(&path, [ok(pdf("x"))]);
        let url = app.fake.web(&path);
        let item = json!({"source": "web", "pdf_url": url, "title": title,
            "authors": ["../.."], "year": 2020});
        let id = app.add(item).await;
        app.wait_state(&id, "done").await;
    }
    assert_eq!(app.names("papers"), [".pids", ".pids-root", "2020"]);
    let names = app.names("papers/2020");
    assert_eq!(names.len(), 9);
    assert!(
        names.iter().all(|n| !n.starts_with('.') && n.len() <= 185),
        "{names:?}"
    );
    // The name is chosen when the job is created, and the same for the same paper.
    let url = url::Url::parse(&app.fake.web("/0.pdf")).unwrap();
    let mut paper = pids_server::paper::Paper::web(&url, titles[0].to_owned());
    paper.year = Some(2020);
    assert!(
        names.contains(&format!("{}.pdf", names::file_stem(&paper))),
        "{names:?}"
    );
}
