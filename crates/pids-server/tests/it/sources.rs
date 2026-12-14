//! Search, lookup, import and the SerpApi key, over the API.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::support::{App, Reply, error_code, late, limited, ok, start_app, status};

const API: &str = "/api/query";

/// A client that leaves when its question has arrived at the source.
async fn leave(app: &App, path: &str, source: &str) {
    let before = app.fake.requests_to(source).len();
    let arrived = async {
        while app.fake.requests_to(source).len() == before {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        _ = app.get(path, &app.cookie) => panic!("it did not leave"),
        () = arrived => {}
    }
}

#[tokio::test]
async fn a_search_gives_papers_and_is_cached() {
    let app = start_app().await;
    app.fake.on(API, [ok(include_str!("fixtures/search.xml"))]);
    let path = "/api/search?q=electronic%20%22two%20words%22%20OR&author=golden&category=cond-mat\
                &from=1999&to=2020&sort=submitted&start=25";
    let page = app.read(path).await;
    assert_eq!(page["total"], 190_304);
    assert_eq!(
        (&page["start"], &page["next_start"]),
        (&json!(25), &json!(50))
    );
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    let mut paper = page["items"][1].clone();
    assert_eq!(paper["abstract"], "The dominant sequence.");
    paper.as_object_mut().unwrap().remove("abstract");
    assert_eq!(
        paper,
        json!({
            "key": "arxiv:1706.03762v7", "source": "arxiv", "arxiv_id": "1706.03762",
            "version": 7, "title": "Café & <tags> on two lines", "authors": ["Ashish Vaswani"],
            "published": "2017-06-12T17:57:34Z", "updated": "2023-08-02T00:41:18Z",
            "year": 2017, "primary_category": "cs.CL", "categories": ["cs.CL"],
            "doi": "10.1000/xyz", "journal_ref": null, "comment": null,
            "page_url": "https://arxiv.org/abs/1706.03762v7",
            "pdf_url": "https://arxiv.org/pdf/1706.03762v7"
        })
    );

    assert_eq!(app.read(path).await["total"], 190_304);
    // A paper of a recent search needs no request either, with and without its version.
    for id in [
        "1706.03762",
        "1706.03762v7",
        "https://arxiv.org/abs/cond-mat/0011267",
    ] {
        app.read(&format!("/api/paper?id={id}")).await;
    }
    let requests = app.fake.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(
        request.query("search_query").unwrap(),
        "all:\"electronic\" AND all:\"two words\" AND au:\"golden\" AND \
         (cat:cond-mat OR cat:cond-mat.*) AND submittedDate:[199901010000 TO 202012312359]"
    );
    for (name, want) in [
        ("sortBy", "submittedDate"),
        ("sortOrder", "descending"),
        ("start", "25"),
        ("max_results", "25"),
    ] {
        assert_eq!(request.query(name).as_deref(), Some(want));
    }
    // Nothing in the request says who asks.
    let agent = concat!("PIDS/", env!("CARGO_PKG_VERSION"), " (paper downloader)");
    assert_eq!(request.headers["user-agent"], agent);
    let mut names: Vec<&str> = request.headers.keys().map(|k| k.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["accept", "host", "user-agent"]);
}

#[tokio::test]
async fn the_end_of_a_search() {
    let app = start_app().await;
    let page = app.read("/api/search?q=x").await;
    assert_eq!(
        (&page["total"], &page["next_start"]),
        (&json!(3), &Value::Null)
    );
    // arXiv shows no more than 10000 results of one search.
    app.fake.set_total(50_000);
    app.fake.on(API, [ok(include_str!("fixtures/search.xml"))]);
    let page = app.read("/api/search?q=x&start=9990").await;
    assert_eq!(page["next_start"], Value::Null);
    assert_eq!(app.fake.requests()[1].query("max_results").unwrap(), "10");
    for bad in [
        "q=x&start=10000",
        "",
        "q=%20",
        "q=x&from=2020&to=2019",
        "start=1",
    ] {
        let refused = app
            .refused("GET", &format!("/api/search?{bad}"), Value::Null)
            .await;
        assert_eq!(refused, (400, "invalid_request".to_owned()), "{bad}");
    }
    assert_eq!(app.fake.requests().len(), 2);
}

#[tokio::test]
async fn requests_to_arxiv_take_turns() {
    let gap = Duration::from_millis(200);
    let app = App::start(|s| s.options.arxiv.gap = gap).await;
    let reads = ["a1", "b1", "c1"].map(|q| {
        let path = format!("/api/search?q={q}");
        let app = &app;
        async move { app.read(&path).await }
    });
    futures_util::future::join_all(reads).await;
    let requests = app.fake.requests();
    assert_eq!(requests.len(), 3);
    for pair in requests.windows(2) {
        let between = pair[1].start - pair[0].end.unwrap();
        assert!(between >= gap, "{between:?}");
    }
}

#[tokio::test]
async fn arxiv_is_asked_again_after_a_refusal() {
    let long = Duration::from_millis(300);
    let app = App::start(|s| s.options.arxiv.long_gap = long).await;
    let good = || ok(include_str!("fixtures/search.xml"));
    app.fake.on(API, [limited(None), limited(None), good()]);
    app.read("/api/search?q=a1").await;
    let requests = app.fake.requests();
    assert_eq!(requests.len(), 3);
    for pair in requests.windows(2) {
        assert!(pair[1].start - pair[0].end.unwrap() >= long);
    }

    // Still refused: the client is told when to come back.
    app.fake.on(API, [limited(None)]);
    let resp = app.get("/api/search?q=b1", &app.cookie).await;
    assert_eq!(resp.status(), 503);
    assert_eq!(resp.headers()["retry-after"], "1");
    assert_eq!(error_code(resp).await, "source_rate_limited");
    assert_eq!(app.fake.requests().len(), 6);

    // A long wait is not spent here, and no request breaks it.
    app.fake.on(API, [limited(Some(600)), good()]);
    for _ in 0..2 {
        let resp = app.get("/api/search?q=c1", &app.cookie).await;
        assert_eq!(resp.status(), 503);
        let wait: u64 = resp.headers()["retry-after"]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!((590..=600).contains(&wait), "{wait}");
    }
    assert_eq!(app.fake.requests().len(), 7);
}

#[tokio::test]
async fn a_pause_is_one_hour_at_most() {
    let app = App::start(|s| s.var("PIDS_SERPAPI_KEY", "goodenv")).await;
    app.fake.on(API, [limited(Some(u64::MAX))]);
    app.fake.on("/search.json", [limited(Some(u64::MAX))]);
    for path in ["/api/search?q=a1", "/api/scholar?q=a1"] {
        let resp = app.get(path, &app.cookie).await;
        assert_eq!(resp.status(), 503);
        let wait = resp.headers()["retry-after"].to_str().unwrap();
        assert!((3590..=3600).contains(&wait.parse().unwrap()), "{wait}");
        assert_eq!(error_code(resp).await, "source_rate_limited");
    }
}

#[tokio::test]
async fn an_arxiv_request_that_hangs_is_tried_again() {
    let app = App::start(|s| s.options.arxiv.timeout = Duration::from_secs(1)).await;
    let good = ok(include_str!("fixtures/search.xml"));
    app.fake.on(API, [Reply::Never, limited(None), good]);
    app.read("/api/search?q=a1").await;
    assert_eq!(app.fake.requests().len(), 3);
}

#[tokio::test]
async fn an_answer_or_an_error_before_the_deadline() {
    let app = App::start(|s| s.options.arxiv.deadline = Duration::from_secs(2)).await;
    app.fake.on(API, [Reply::Never]);
    let start = Instant::now();
    // The second one only waits for its turn. When it gets it, the time is over, or too
    // short for the pause between two requests: then it is told when to come back.
    let (first, second) = tokio::join!(
        app.refused("GET", "/api/search?q=a1", Value::Null),
        app.refused("GET", "/api/search?q=b1", Value::Null),
    );
    let mut found = [first, second];
    found.sort();
    let unavailable = (502, "source_unavailable".to_owned());
    assert_eq!(found[0], unavailable);
    let pause = (503, "source_rate_limited".to_owned());
    assert!(found[1] == unavailable || found[1] == pause, "{found:?}");
    assert!(
        start.elapsed() < Duration::from_secs(8),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn the_same_question_at_the_same_time_is_asked_once() {
    let app = App::start(|s| s.options.arxiv.gap = Duration::from_millis(200)).await;
    let good = ok(include_str!("fixtures/search.xml"));
    app.fake.on(API, [late(300, good)]);
    let same = async |path: &str| {
        let asks = (0..4).map(|_| app.read(path));
        futures_util::future::join_all(asks).await
    };
    same("/api/search?q=a1").await;
    assert_eq!(app.fake.requests().len(), 1);
    app.fake.reset(API);
    same("/api/paper?id=1810.04805").await;
    assert_eq!(app.fake.requests().len(), 2);
}

#[tokio::test]
async fn an_arxiv_client_that_leaves() {
    let gap = Duration::from_millis(500);
    let app = App::start(|s| s.options.arxiv.gap = gap).await;
    app.fake
        .on(API, [Reply::Never, ok(include_str!("fixtures/search.xml"))]);
    leave(&app, "/api/search?q=a1", API).await;
    let left = Instant::now();
    // The turn is free again, and the distance stays.
    app.read("/api/search?q=b1").await;
    let requests = app.fake.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].start - left >= gap - Duration::from_millis(50));
    assert!(requests[1].start - left < Duration::from_secs(5));
}

#[tokio::test]
async fn an_arxiv_that_hangs_or_talks_nonsense() {
    let app = App::start(|s| s.options.arxiv.timeout = Duration::from_secs(1)).await;
    let get = || app.refused("GET", "/api/search?q=a1", Value::Null);
    let unavailable = (502, "source_unavailable".to_owned());
    app.fake.on(API, [Reply::Never]);
    assert_eq!(get().await, unavailable);
    assert_eq!(app.fake.requests().len(), 3);
    for (reply, requests) in [
        (ok("<html>Sorry</html>"), 1),
        (ok("Rate exceeded."), 1),
        (status(500), 3),
        (status(403), 1),
        (status(400), 1),
    ] {
        let before = app.fake.requests().len();
        let text = format!("{reply:?}");
        app.fake.on(API, [reply]);
        assert_eq!(get().await, unavailable, "{text}");
        assert_eq!(app.fake.requests().len() - before, requests, "{text}");
    }
    // An empty page in the middle of the results is an error of arXiv, not the end.
    app.fake.reset(API);
    app.fake.set_total(100);
    let empty = app.refused("GET", "/api/search?q=a1&start=50", Value::Null);
    assert_eq!(empty.await, unavailable);
    // The errors were not cached.
    app.read("/api/search?q=a1").await;
}

#[tokio::test]
async fn papers_by_id() {
    let app = start_app().await;
    let paper = app.read("/api/paper?id=arXiv:1706.03762v5").await;
    assert_eq!(paper["key"], "arxiv:1706.03762v5");
    let paper = app.read("/api/paper?id=1706.03762").await;
    assert_eq!(paper["key"], "arxiv:1706.03762v7");
    let old = app.read("/api/paper?id=cond-mat/0011267").await;
    assert_eq!(old["arxiv_id"], "cond-mat/0011267");
    // An empty feed, a version that is not there, and an archive that is not there.
    for id in ["2401.99999", "1706.03762v99", "foo-bar/0101001v2"] {
        let refused = app
            .refused("GET", &format!("/api/paper?id={id}"), Value::Null)
            .await;
        assert_eq!(refused, (404, "paper_not_found".to_owned()), "{id}");
    }
    for bad in ["nonsense", "", "1706.03762,1810.04805"] {
        let refused = app
            .refused("GET", &format!("/api/paper?id={bad}"), Value::Null)
            .await;
        assert_eq!(refused, (400, "invalid_request".to_owned()), "{bad}");
    }
}

#[tokio::test]
async fn match_compares_titles() {
    let app = start_app().await;
    let found = async |query: &str| {
        let answer = app.read(&format!("/api/match?{query}")).await;
        assert!(answer.as_object().unwrap().contains_key("paper"));
        answer["paper"]["arxiv_id"].as_str().map(str::to_owned)
    };
    let id = Some("1706.03762".to_owned());
    assert_eq!(found("title=attention%20is%20all%20you%20need!").await, id);
    assert_eq!(
        found("title=Attention-Is-All-You-Need&author=VASWANI").await,
        id
    );
    assert_eq!(
        found("title=Attention%20is%20all%20you%20need&author=Smith").await,
        None
    );
    assert_eq!(found("title=Attention%20is%20all").await, None);
    let query = app.fake.requests()[0].query("search_query").unwrap();
    assert!(
        query.starts_with("ti:\"attention is all you need\" OR (ti:"),
        "{query}"
    );
    let bad = app.refused("GET", "/api/match?title=!!", Value::Null).await;
    assert_eq!(bad, (400, "invalid_request".to_owned()));
}

#[tokio::test]
async fn import_reads_without_the_network() {
    let app = start_app().await;
    let text = "@article{vaswani2017attention, title={Attention is all you need}, \
                author={Vaswani, Ashish}, year={2017}, journal={arXiv preprint arXiv:1706.03762}}\n\
                https://example.org/a.pdf\nwhat is this\n";
    let (code, body) = app.send("POST", "/api/import", json!({"text": text})).await;
    assert_eq!(code, 200);
    assert_eq!(
        body,
        json!({"entries": [
            {"title": "Attention is all you need", "authors": ["Vaswani, Ashish"], "year": 2017,
             "doi": null, "arxiv_id": "1706.03762", "page_url": null, "pdf_url": null,
             "input": "vaswani2017attention"},
            {"title": null, "authors": [], "year": null, "doi": null, "arxiv_id": null,
             "page_url": null, "pdf_url": "https://example.org/a.pdf",
             "input": "https://example.org/a.pdf"}
        ], "ignored": 1})
    );
    // Quotes and line ends make the JSON longer than the text.
    let long = format!("1706.03762{}", "\n\"".repeat(500_000));
    let (code, body) = app.send("POST", "/api/import", json!({"text": long})).await;
    assert_eq!((code, &body["ignored"]), (200, &json!(500_000)));
    for bad in ["nothing", &"x".repeat(1024 * 1024 + 1)] {
        let refused = app
            .refused("POST", "/api/import", json!({"text": bad}))
            .await;
        assert_eq!(refused, (400, "invalid_request".to_owned()));
    }
    assert!(app.fake.requests().is_empty());
}

// ---- Google Scholar ----

fn results() -> Reply {
    ok(json!({
        "search_metadata": {"status": "Success"},
        "search_information": {"total_results": 5_820_000},
        "organic_results": [
            {"title": "Attention is all you need", "link": "https://proceedings.neurips.cc/p.html",
             "snippet": "The dominant…",
             "publication_info": {"summary":
                "A Vaswani, N Shazeer… - Advances in neural …, 2017 - proceedings.neurips.cc"},
             "resources": [{"file_format": "PDF", "link": "https://proceedings.neurips.cc/p.pdf"}],
             "inline_links": {"cited_by": {"total": 120_000,
                "link": "https://scholar.google.com/scholar?cites=1"}}},
            {"title": "[CITATION] A book", "publication_info": {"summary": "J Doe - 1999"}}
        ],
        "serpapi_pagination": {"next": "https://serpapi.com/search.json?start=10"}
    })
    .to_string())
}

#[tokio::test]
async fn scholar_needs_a_key_and_uses_it() {
    let app = start_app().await;
    let search = "/api/scholar?q=attention&from=2017";
    let missing = app.refused("GET", search, Value::Null).await;
    assert_eq!(missing, (409, "scholar_key_missing".to_owned()));
    let settings = app.read("/api/settings").await;
    assert_eq!(
        (
            &settings["scholar_key_set"],
            &settings["scholar_key_source"]
        ),
        (&json!(false), &Value::Null)
    );

    // SerpApi refuses the first key. The second one is not a key at all.
    for bad in ["wrongkey", "a b"] {
        let refused = app
            .refused("PUT", "/api/scholar/key", json!({"key": bad}))
            .await;
        assert_eq!(refused, (400, "invalid_key".to_owned()));
    }
    assert_eq!(app.fake.requests().len(), 1);
    assert!(!app.dir.path().join("data/serpapi_key").exists());

    let (code, settings) = app
        .send("PUT", "/api/scholar/key", json!({"key": " goodkey1 "}))
        .await;
    assert_eq!(code, 200);
    assert_eq!(settings["scholar_key_source"], "ui");
    assert_eq!(settings["scholar_searches_left"], 240);
    assert!(!settings.to_string().contains("goodkey1"));

    app.fake.on("/search.json", [results()]);
    let page = app.read(search).await;
    assert_eq!(
        (&page["total"], &page["next_start"]),
        (&json!(5_820_000), &json!(10))
    );
    assert_eq!(
        page["items"][0],
        json!({
            "title": "Attention is all you need", "authors": ["A Vaswani", "N Shazeer"],
            "summary": "A Vaswani, N Shazeer… - Advances in neural …, 2017 - proceedings.neurips.cc",
            "snippet": "The dominant…", "year": 2017, "cited_by": 120_000,
            "cited_by_url": "https://scholar.google.com/scholar?cites=1",
            "page_url": "https://proceedings.neurips.cc/p.html",
            "pdf_url": "https://proceedings.neurips.cc/p.pdf", "arxiv_id": null
        })
    );
    assert_eq!(page["items"][1]["page_url"], Value::Null);
    assert!(!page.to_string().contains("goodkey1"));
    // The same search again is free.
    app.read(search).await;
    let sent = app.fake.requests_to("/search.json");
    assert_eq!(sent.len(), 1);
    for (name, want) in [
        ("engine", "google_scholar"),
        ("q", "attention"),
        ("as_ylo", "2017"),
        ("start", "0"),
        ("num", "10"),
        ("api_key", "goodkey1"),
    ] {
        assert_eq!(sent[0].query(name).as_deref(), Some(want));
    }
    assert_eq!(sent[0].query("as_yhi"), None);
    assert_eq!(
        app.read("/api/settings").await["scholar_searches_left"],
        239
    );

    // It survives a restart, and wins over the environment until it is deleted.
    let app = app.restart(|s| s.var("PIDS_SERPAPI_KEY", "goodenv")).await;
    assert_eq!(app.read("/api/settings").await["scholar_key_source"], "ui");
    let (code, settings) = app.send("DELETE", "/api/scholar/key", json!({})).await;
    assert_eq!(
        (code, &settings["scholar_key_source"]),
        (200, &json!("env"))
    );
    assert_eq!(settings["scholar_searches_left"], Value::Null);
    app.fake.on("/search.json", [results()]);
    app.read(search).await;
    let last = app.fake.requests_to("/search.json").pop().unwrap();
    assert_eq!(last.query("api_key").as_deref(), Some("goodenv"));
    assert_eq!(
        app.read("/api/settings").await["scholar_searches_left"],
        240
    );
}

#[tokio::test]
async fn errors_of_serpapi() {
    let app = App::start(|s| s.var("PIDS_SERPAPI_KEY", "goodenv")).await;
    let nothing = json!({"search_information": {"organic_results_state": "Fully empty"},
        "error": "Google hasn't returned any results for this query."});
    app.fake.on("/search.json", [ok(nothing.to_string())]);
    let page = app.read("/api/scholar?q=nothing").await;
    assert_eq!(
        page,
        json!({"items": [], "total": null, "start": 0, "next_start": null})
    );
    let echo = json!({"error": "bad request with goodenv"}).to_string();
    for (reply, code, name) in [
        (limited(None), 503, "source_rate_limited"),
        (status(401), 400, "invalid_key"),
        (status(500), 502, "source_unavailable"),
        (ok("nonsense goodenv"), 502, "source_unavailable"),
        (ok(echo), 502, "source_unavailable"),
    ] {
        app.fake.on("/search.json", [reply]);
        let (status, body) = app.send("GET", "/api/scholar?q=x", Value::Null).await;
        assert_eq!((status, &body["error"]["code"]), (code, &json!(name)));
        assert!(!body.to_string().contains("goodenv"), "{body}");
    }
    let before = app.fake.requests().len();
    for bad in ["q=", "q=x&from=1", "q=x&start=5000", "from=2000"] {
        let refused = app
            .refused("GET", &format!("/api/scholar?{bad}"), Value::Null)
            .await;
        assert_eq!(refused, (400, "invalid_request".to_owned()), "{bad}");
    }
    assert_eq!(app.fake.requests().len(), before);
}

#[tokio::test]
async fn a_paid_search_is_kept_when_the_client_leaves() {
    let app = App::start(|s| s.var("PIDS_SERPAPI_KEY", "goodenv")).await;
    app.fake.on("/search.json", [late(3000, results())]);
    let path = "/api/scholar?q=attention";
    leave(&app, path, "/search.json").await;
    // Two more leave while they wait for their turn: they cost nothing.
    for q in ["b1", "c1"] {
        let path = format!("/api/scholar?q={q}");
        let get = app.get(&path, &app.cookie);
        let left = tokio::time::timeout(Duration::from_millis(100), get).await;
        assert!(left.is_err());
    }
    assert_eq!(app.read(path).await["total"], 5_820_000);
    app.read("/api/scholar?q=d1").await;
    let asked = app.fake.requests_to("/search.json");
    let asked: Vec<_> = asked.iter().map(|r| r.query("q").unwrap()).collect();
    assert_eq!(asked, ["attention", "d1"]);
}
