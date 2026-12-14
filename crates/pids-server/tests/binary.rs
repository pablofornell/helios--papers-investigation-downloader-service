//! The real program: it starts only with a password, answers, and stops on a signal.

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn program(dir: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pids-server"));
    command
        .env_clear()
        .env("PIDS_BIND", "127.0.0.1:0")
        .env("PIDS_DATA_DIR", dir.join("data"))
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

#[test]
fn it_refuses_to_start_without_a_password() {
    let dir = tempfile::tempdir().unwrap();
    for password in [None, Some("")] {
        let mut command = program(dir.path());
        if let Some(password) = password {
            command.env("PIDS_PASSWORD", password);
        }
        let output = command.output().unwrap();
        assert!(!output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("PIDS_PASSWORD must be set"), "{text}");
    }
    assert!(!dir.path().join("data").exists());
}

#[tokio::test]
async fn it_answers_and_stops() {
    let dir = tempfile::tempdir().unwrap();
    // A free port: nothing in the log says which one the system chose.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut child = program(dir.path())
        .env("PIDS_BIND", format!("127.0.0.1:{port}"))
        .env("PIDS_PASSWORD", "a-long-password")
        .spawn()
        .unwrap();
    let mut log = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    log.read_line(&mut first).unwrap();
    assert!(first.contains("starting pids-server"), "{first}");

    let url = format!("http://127.0.0.1:{port}/api/health");
    let end = Instant::now() + Duration::from_secs(30);
    let health = loop {
        match reqwest::get(&url).await {
            Ok(answer) => break answer.text().await.unwrap(),
            Err(e) => assert!(Instant::now() < end, "{e}"),
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let version = env!("CARGO_PKG_VERSION");
    let want = format!(r#"{{"service":"pids","status":"ok","version":"{version}"}}"#);
    assert_eq!(health, want);

    // A second one by mistake does not touch the data of the first one.
    let download = dir.path().join("data/tmp/job.pdf");
    std::fs::write(&download, "half").unwrap();
    let mut second = program(dir.path());
    second
        .env("PIDS_BIND", format!("127.0.0.1:{port}"))
        .env("PIDS_PASSWORD", "a-long-password");
    let output = second.output().unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("cannot listen on"), "{text}");
    assert!(download.exists());

    let pid = rustix::process::Pid::from_child(&child);
    rustix::process::kill_process(pid, rustix::process::Signal::TERM).unwrap();
    assert!(child.wait().unwrap().success());
    let mut rest = String::new();
    log.read_to_string(&mut rest).unwrap();
    assert!(rest.contains("shut down"), "{rest}");
    assert!(!(first + &rest).contains("a-long-password"));
}
