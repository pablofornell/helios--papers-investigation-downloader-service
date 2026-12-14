//! Storages that go away, hang or fail, and servers that die in the middle of a job.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use pids_server::storage::{FsHook, FsOp};
use serde_json::{Value, json};

use crate::support::{App, Reply, ok, path_text, pdf, start_app};

/// What the storage does now.
const WORKS: u32 = 0;
const HANGS: u32 = 1;
const FAILS: u32 = 2;
const IS_FULL: u32 = 3;
const REFUSES: u32 = 4;

/// A storage with faults that can be switched on. Only writes fail; everything hangs.
fn faulty() -> (Arc<AtomicU32>, FsHook) {
    let mode = Arc::new(AtomicU32::new(WORKS));
    let now = Arc::clone(&mode);
    let hook: FsHook = Arc::new(move |op, _| {
        while now.load(Ordering::SeqCst) == HANGS {
            std::thread::sleep(Duration::from_millis(5));
        }
        let errno = |e: rustix::io::Errno| Err(io::Error::from(e));
        match now.load(Ordering::SeqCst) {
            FAILS if op == FsOp::Rename => errno(rustix::io::Errno::IO),
            IS_FULL if op == FsOp::Write => errno(rustix::io::Errno::NOSPC),
            REFUSES if op == FsOp::Write => errno(rustix::io::Errno::ACCESS),
            _ => Ok(()),
        }
    });
    (mode, hook)
}

#[tokio::test]
async fn a_job_waits_until_the_storage_is_back() {
    let app = App::ready(|_| {}).await;
    let marker = app.papers().join(".pids-root");
    let state = async || app.read("/api/storage").await["state"].clone();
    assert_eq!(state().await, "ok");
    // The share is not mounted: its folder is there, but empty.
    std::fs::remove_file(&marker).unwrap();
    app.fake.on("/a", [ok(pdf("x"))]);
    let id = app.add_web("/a").await;
    app.wait_reason(&id, "storage_unavailable").await;
    assert_eq!(app.names("data/tmp"), [format!("{id}.pdf")]);
    assert!(app.names("papers").is_empty());
    let end = Instant::now() + Duration::from_secs(20);
    while state().await != "not_initialized" {
        assert!(Instant::now() < end);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    std::fs::write(&marker, "").unwrap();
    let job = app.wait_state(&id, "done").await;
    // The file did not come from the network again.
    assert_eq!(job["attempts"], 1);
    assert_eq!(app.fake.requests_to("/a").len(), 1);
    assert_eq!(app.names("papers/undated").len(), 3);
    assert!(app.names("data/tmp").is_empty());
}

#[tokio::test]
async fn a_hung_storage_blocks_nothing() {
    let (mode, hook) = faulty();
    let app = App::ready(|s| {
        s.options.fs_hook = Some(hook);
        s.options.limits.probe_timeout = Duration::from_millis(500);
        s.options.limits.write_stall = Duration::from_millis(500);
    })
    .await;
    app.fake.on("/a", [ok(pdf("a"))]);
    app.fake.on("/b", [ok(pdf("b"))]);
    let done = app.add_web("/a").await;
    app.wait_state(&done, "done").await;

    mode.store(HANGS, Ordering::SeqCst);
    let a = app.add_web("/b").await;
    app.wait_reason(&a, "storage_unavailable").await;
    // Everything else answers, also what needs the storage.
    let start = Instant::now();
    app.read("/api/jobs").await;
    app.read("/api/settings").await;
    app.read("/api/storage").await;
    let path = path_text(app.papers());
    let test = app.refused("POST", "/api/storage/test", json!({"path": path}));
    assert_eq!(test.await, (503, "storage_unavailable".to_owned()));
    let pdf_path = format!("/api/jobs/{done}/pdf");
    for _ in 0..3 {
        let refused = app.refused("GET", &pdf_path, Value::Null).await;
        assert_eq!(refused, (503, "storage_unavailable".to_owned()));
    }
    assert!(start.elapsed() < Duration::from_secs(15));
    let (code, _) = app
        .send("POST", &format!("/api/jobs/{a}/cancel"), json!({}))
        .await;
    assert_eq!(code, 200);

    // The thread that hung must not place the file of the cancelled job.
    app.fake.on("/c", [ok(pdf("c"))]);
    let c = app.add_web("/c").await;
    app.wait_reason(&c, "storage_unavailable").await;
    mode.store(WORKS, Ordering::SeqCst);
    let job = app.wait_state(&c, "done").await;
    assert_eq!(app.names("papers/undated").len(), 6);
    assert!(std::path::Path::new(job["path"].as_str().unwrap()).exists());

    // The server stops, whatever the storage does.
    mode.store(HANGS, Ordering::SeqCst);
    app.fake.on("/d", [ok(pdf("d"))]);
    let d = app.add_web("/d").await;
    app.wait_reason(&d, "storage_unavailable").await;
    let start = Instant::now();
    app.state.queue.shutdown().await;
    assert!(start.elapsed() < Duration::from_secs(4));
    mode.store(WORKS, Ordering::SeqCst);
}

#[tokio::test]
async fn errors_of_the_storage() {
    let (mode, hook) = faulty();
    let app = App::ready(|s| s.options.fs_hook = Some(hook)).await;
    for (fault, code) in [
        (IS_FULL, "insufficient_space"),
        (REFUSES, "storage_unavailable"),
    ] {
        mode.store(fault, Ordering::SeqCst);
        let path = format!("/{code}");
        app.fake.on(&path, [ok(pdf("x"))]);
        let id = app.add_web(&path).await;
        assert_eq!(app.wait_error(&id).await.0, code);
    }
    // An error that can go away.
    mode.store(FAILS, Ordering::SeqCst);
    app.fake.on("/a", [ok(pdf("x"))]);
    let id = app.add_web("/a").await;
    app.wait_reason(&id, "storage_unavailable").await;
    assert!(app.names("papers/undated").is_empty());
    mode.store(WORKS, Ordering::SeqCst);
    app.wait_state(&id, "done").await;
    assert!(app.names("papers/.pids").is_empty());
}

#[tokio::test]
async fn cancel_while_the_job_waits() {
    let app = App::ready(|s| {
        s.options.limits.storage_retry = Duration::from_secs(3600);
        s.options.download.backoff = Duration::from_secs(3600);
    })
    .await;
    // For the storage, for the network, and for an answer.
    std::fs::remove_file(app.papers().join(".pids-root")).unwrap();
    app.fake.on("/a", [ok(pdf("x"))]);
    app.fake.on("/c", [Reply::Never]);
    for (path, reason) in [
        ("/a", "storage_unavailable"),
        ("/b", "paper_not_found"),
        ("/c", "nothing"),
    ] {
        if path == "/b" {
            app.fake.on("/b", [crate::support::status(500)]);
        }
        let id = app.add_web(path).await;
        match path {
            "/a" => drop(app.wait_reason(&id, reason).await),
            "/b" => drop(app.wait_reason(&id, "network_retry").await),
            _ => drop(app.wait_state(&id, "running").await),
        }
        let (code, _) = app
            .send("POST", &format!("/api/jobs/{id}/cancel"), json!({}))
            .await;
        assert_eq!(code, 200);
    }
    // The queue goes on.
    std::fs::write(app.papers().join(".pids-root"), "").unwrap();
    app.fake.on("/d", [ok(pdf("x"))]);
    let id = app.add_web("/d").await;
    app.wait_state(&id, "done").await;
    assert!(app.names("data/tmp").is_empty());
    assert_eq!(app.names("papers/undated").len(), 3);
}

#[tokio::test]
async fn a_crash_in_the_middle_of_a_job() {
    let app = App::ready(|_| {}).await;
    let hang = Reply::Partial {
        announced: 5000,
        body: pdf("x")[..2000].to_vec(),
        hang: true,
    };
    app.fake.on("/a", [hang, ok(pdf("x"))]);
    let id = app.add_web("/a").await;
    app.wait(&id, "downloading", |j| j["done_bytes"] == 2000)
        .await;
    // A clean stop puts the job back.
    let app = app
        .restart(|s| s.vars.insert("X".into(), "".into()).map_or((), drop))
        .await;
    let job = app.wait_state(&id, "done").await;
    assert_eq!(job["attempts"], 1);

    // After a crash the database still says "running", and parts are left everywhere.
    app.send("POST", "/api/queue/pause", json!({})).await;
    app.fake.on("/b", [ok(pdf("b"))]);
    let b = app.add_web("/b").await;
    app.state.queue.shutdown().await;
    let data = app.dir.path().join("data");
    let db = rusqlite::Connection::open(data.join("pids.db")).unwrap();
    let running = "UPDATE jobs SET state = 'running', started_at = '2020-01-01T00:00:00Z'
                   WHERE id = ?1";
    assert_eq!(db.execute(running, [&b]).unwrap(), 1);
    drop(db);
    std::fs::write(data.join(format!("tmp/{b}.pdf")), "half").unwrap();
    std::fs::write(data.join("tmp/other.pdf"), "half").unwrap();
    std::fs::write(app.papers().join(format!(".pids/{b}.part")), "half").unwrap();
    let app = app.restart(|_| {}).await;
    assert!(app.names("data/tmp").is_empty());
    let job = app.job(&b).await;
    assert_eq!(
        (&job["state"], &job["started_at"]),
        (&json!("queued"), &Value::Null)
    );
    app.send("POST", "/api/queue/resume", json!({})).await;
    let job = app.wait_state(&b, "done").await;
    assert_eq!(
        std::fs::read(job["path"].as_str().unwrap()).unwrap(),
        pdf("b")
    );
    assert!(app.names("papers/.pids").is_empty());
}

#[tokio::test]
async fn an_old_folder_that_is_gone_does_not_hold_the_queue() {
    let app = App::ready(|s| {
        s.options.queue.old_storage_wait = Duration::from_millis(1500);
        s.options.limits.storage_retry = Duration::from_secs(3600);
    })
    .await;
    app.send("POST", "/api/queue/pause", json!({})).await;
    app.fake.on("/a", [ok(pdf("a"))]);
    app.fake.on("/b", [ok(pdf("b"))]);
    let a = app.add_web("/a").await;
    let other = app.dir.path().canonicalize().unwrap().join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join(".pids-root"), "").unwrap();
    let other = path_text(other);
    let put = json!({"paper_path": other});
    assert_eq!(app.send("PUT", "/api/settings", put).await.0, 200);
    let b = app.add_web("/b").await;
    std::fs::remove_file(app.papers().join(".pids-root")).unwrap();
    app.send("POST", "/api/queue/resume", json!({})).await;
    app.wait_reason(&a, "storage_unavailable").await;
    let start = Instant::now();
    assert_eq!(app.wait_error(&a).await.0, "storage_unavailable");
    assert!(start.elapsed() > Duration::from_secs(1));
    app.wait_state(&b, "done").await;

    // A retry goes to the folder of today.
    let retry = format!("/api/jobs/{a}/retry");
    let (code, job) = app.send("POST", &retry, json!({})).await;
    assert_eq!(code, 200);
    assert!(job["path"].as_str().unwrap().starts_with(&other));
    let job = app.wait_state(&a, "done").await;
    let content = std::fs::read(job["path"].as_str().unwrap()).unwrap();
    assert_eq!(content, pdf("a"));
    assert_eq!(app.names("other/undated").len(), 6);

    // The folder of the settings is waited for as long as it takes.
    std::fs::remove_file(std::path::Path::new(&other).join(".pids-root")).unwrap();
    app.fake.on("/c", [ok(pdf("c"))]);
    let c = app.add_web("/c").await;
    app.wait_reason(&c, "storage_unavailable").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(app.job(&c).await["state"], "running");
}

#[tokio::test]
async fn the_paper_folder() {
    let app = start_app().await;
    let path = path_text(app.papers());
    let storage = app.read("/api/storage").await;
    assert_eq!(
        storage,
        json!({"state": "not_configured", "path": null, "free_bytes": null,
               "total_bytes": null, "message": null})
    );
    let settings = app.read("/api/settings").await;
    assert_eq!(settings["paper_path"], Value::Null);
    assert_eq!(settings["version"], env!("CARGO_PKG_VERSION"));

    let body = json!({"path": format!("{path}/")});
    let (code, test) = app.send("POST", "/api/storage/test", body.clone()).await;
    assert_eq!(code, 200);
    assert_eq!(
        (
            &test["path"],
            &test["exists"],
            &test["writable"],
            &test["initialized"]
        ),
        (&json!(path), &json!(true), &json!(true), &json!(false))
    );
    assert!(test["free_bytes"].is_u64() && test["is_network"].is_boolean());
    let put = json!({"paper_path": path});
    let refused = app.refused("PUT", "/api/settings", put.clone()).await;
    assert_eq!(refused, (409, "not_initialized".to_owned()));
    let (code, test) = app.send("POST", "/api/storage/initialize", body).await;
    assert_eq!((code, &test["initialized"]), (200, &json!(true)));
    let (code, settings) = app.send("PUT", "/api/settings", put).await;
    assert_eq!((code, &settings["paper_path"]), (200, &json!(path)));
    let storage = app.read("/api/storage").await;
    assert_eq!(
        (&storage["state"], &storage["path"]),
        (&json!("ok"), &json!(path))
    );

    for (bad, code, name) in [
        ("relative", 400, "invalid_path"),
        ("/etc", 400, "path_not_allowed"),
        (&format!("{path}/../.."), 400, "invalid_path"),
        (&format!("{path}/missing"), 503, "storage_unavailable"),
    ] {
        let refused = app
            .refused("PUT", "/api/settings", json!({"paper_path": bad}))
            .await;
        assert_eq!(refused, (code, name.to_owned()), "{bad}");
    }
    assert_eq!(app.read("/api/settings").await["paper_path"], json!(path));

    // Old jobs keep their folder, new ones use the new one.
    app.send("POST", "/api/queue/pause", json!({})).await;
    app.fake.on("/a", [ok(pdf("x"))]);
    app.fake.on("/b", [ok(pdf("x"))]);
    let a = app.add_web("/a").await;
    let other = path_text(app.dir.path().canonicalize().unwrap().join("other"));
    std::fs::create_dir(&other).unwrap();
    let (code, _) = app
        .send("POST", "/api/storage/initialize", json!({"path": other}))
        .await;
    assert_eq!(code, 200);
    let put = json!({"paper_path": other});
    assert_eq!(app.send("PUT", "/api/settings", put).await.0, 200);
    let b = app.add_web("/b").await;
    app.send("POST", "/api/queue/resume", json!({})).await;
    for (id, root) in [(a, path), (b, other)] {
        let job = app.wait_state(&id, "done").await;
        assert!(job["path"].as_str().unwrap().starts_with(&root));
    }
}
