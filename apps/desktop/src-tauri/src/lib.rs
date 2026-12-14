//! PIDS desktop shell (Tauri 2): a thin window around a web app served on the LAN.
//!
//! The window first shows the bundled setup page (local origin), asks for the server
//! address, saves it and navigates there. Only the local pages can call app commands.
//! Links to other sites (arXiv, DOI, publishers, links inside PDFs) go to the system browser, if
//! they are plain `http(s)`; every other link is refused. A file the page saves (the BibTeX
//! export, a `blob:` URL of the server's page) goes to the downloads folder.

mod config;
mod external;
mod reach;
mod server_url;
mod watch;

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use url::Url;

use external::RateLimit;
use reach::Failure;
use server_url::{describe_target, normalize, origin_string, same_origin};
use watch::ConnectWatch;

const MAIN_WINDOW: &str = "main";
const MENU_CHANGE_SERVER: &str = "change-server";
const MENU_RELOAD: &str = "reload";
/// How long the saved server gets to load its page before the window returns to setup.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Shared between the commands, the menu and the navigation filter.
struct AppState {
    config_dir: PathBuf,
    /// Origin of the bundled pages (`tauri://localhost/`, or `http(s)://tauri.localhost/`).
    local_base: Url,
    /// The saved server; the only remote origin the window may visit.
    server: Mutex<Option<Url>>,
    /// The running attempt to load the saved server's page, if any.
    connect: ConnectWatch,
    /// Limits how often a page can make the app launch the system browser.
    browser_limit: RateLimit,
}

impl AppState {
    fn server(&self) -> Option<Url> {
        self.server
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_server(&self, server: Url) {
        *self.server.lock().unwrap_or_else(PoisonError::into_inner) = Some(server);
    }

    /// URL of the setup page with the given query parameters.
    fn setup_url(&self, params: &[(&str, &str)]) -> Url {
        setup_url(&self.local_base, params)
    }
}

fn setup_url(base: &Url, params: &[(&str, &str)]) -> Url {
    let mut url = base.join("index.html").expect("static path");
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    url
}

/// Navigation filter: bundled pages and the saved server, nothing else. A `blob:` URL that
/// the server's page made counts as the server (the BibTeX export is a click on one).
fn is_allowed(url: &Url, local_base: &Url, server: Option<&Url>) -> bool {
    same_origin(url, local_base)
        || server.is_some_and(|s| same_origin(url, s) || is_blob_of(url, s))
}

/// Whether `url` is `blob:<origin of server>/<id>`. The browser makes such a URL only for
/// the page of that origin, so it holds the server's own data.
fn is_blob_of(url: &Url, server: &Url) -> bool {
    url.scheme() == "blob"
        && Url::parse(url.path()).is_ok_and(|inner| {
            inner.username().is_empty() && inner.password().is_none() && same_origin(&inner, server)
        })
}

/// What the page may save to disk: a file from the saved server (`/api/...`) or a `blob:`
/// of its page. Nothing from another origin.
fn is_allowed_download(url: &Url, server: Option<&Url>) -> bool {
    server.is_some_and(|s| same_origin(url, s) || is_blob_of(url, s))
}

/// Whether the download target stays where the web view put it: an absolute path without
/// `..`, so a file name from the page cannot climb out of the downloads folder.
fn is_safe_destination(path: &Path) -> bool {
    path.is_absolute() && !path.components().any(|c| matches!(c, Component::ParentDir))
}

fn app_local_base() -> Url {
    // Matches what Tauri serves the embedded assets from on each platform.
    let base = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost/"
    } else {
        "tauri://localhost/"
    };
    Url::parse(base).expect("static url")
}

/// Checks that `server` is a PIDS server, on a blocking thread.
async fn probe(server: Url) -> Result<(), Failure> {
    tauri::async_runtime::spawn_blocking(move || reach::check(&server))
        .await
        .map_err(|e| Failure::Unreachable(e.to_string()))?
}

fn main_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    app.get_webview_window(MAIN_WINDOW)
        .ok_or_else(|| "The window is gone.".to_string())
}

/// Called by the setup page. Validates the address, checks that a PIDS server answers
/// there, saves it and moves the window there. The errors are shown to the user as they are.
#[tauri::command]
async fn connect_server(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: String,
) -> Result<(), String> {
    let server = normalize(&url).map_err(|e| e.to_string())?;
    let origin = origin_string(&server);
    // The attempt starts before the probe, so that "Change server" or a newer attempt
    // can cancel this one while it waits.
    let attempt = state.connect.arm();
    let reachable = probe(server.clone()).await;
    if !state.connect.is_current(attempt) {
        return Err("Cancelled.".into());
    }
    if let Err(failure) = reachable {
        state.connect.finish(attempt);
        eprintln!("pids-desktop: {origin} rejected: {failure:?}");
        return Err(failure.message(&origin));
    }
    config::save(&state.config_dir, &config::Config::with_server(&server)).map_err(|e| {
        state.connect.finish(attempt);
        format!("Could not save the setting: {e}")
    })?;
    // The filter must know the new origin before the window navigates there.
    state.set_server(server.clone());
    spawn_connect_timeout(app.clone(), attempt);
    let window = main_window(&app)?;
    window.navigate(server).map_err(|e| e.to_string())
}

/// Sends the window back to the setup page with a message, but only if attempt `id`
/// is still the running one (not loaded, not replaced, not abandoned by the user).
fn give_up(app: &AppHandle, id: u64, params: &[(&str, &str)]) {
    let Some(state) = app.try_state::<Arc<AppState>>() else {
        return;
    };
    if state.connect.finish(id) {
        back_to_setup(app, &state, params);
    }
}

fn back_to_setup(app: &AppHandle, state: &AppState, params: &[(&str, &str)]) {
    eprintln!("pids-desktop: returning to the setup page ({params:?})");
    match main_window(app) {
        Ok(window) => {
            if let Err(e) = window.navigate(state.setup_url(params)) {
                eprintln!("pids-desktop: could not return to setup: {e}");
            }
        }
        Err(e) => eprintln!("pids-desktop: {e}"),
    }
}

/// After [`CONNECT_TIMEOUT`], returns to the setup page unless the attempt has ended.
fn spawn_connect_timeout(app: AppHandle, id: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(CONNECT_TIMEOUT);
        let Some(state) = app.try_state::<Arc<AppState>>() else {
            return;
        };
        if !state.connect.is_current(id) {
            return;
        }
        let server = state
            .server()
            .map(|s| origin_string(&s))
            .unwrap_or_default();
        eprintln!("pids-desktop: {server} did not load in time");
        give_up(&app, id, &[("error", "timeout"), ("server", &server)]);
    });
}

/// Start-up: go straight to the saved server, or back to the setup page with a message.
async fn open_saved_server(app: AppHandle, state: Arc<AppState>, server: Url) {
    let origin = origin_string(&server);
    // The timer covers the probe and the page load together.
    let attempt = state.connect.arm();
    spawn_connect_timeout(app.clone(), attempt);
    let reachable = probe(server.clone()).await;
    // The user may have picked "Change server" while the probe ran.
    if !state.connect.is_current(attempt) {
        return;
    }
    match reachable {
        Ok(()) => match main_window(&app) {
            Ok(window) => {
                if let Err(e) = window.navigate(server) {
                    eprintln!("pids-desktop: navigation failed: {e}");
                }
            }
            Err(e) => eprintln!("pids-desktop: {e}"),
        },
        Err(failure) => {
            eprintln!("pids-desktop: {origin} rejected: {failure:?}");
            let mut params = vec![("error", failure.code())];
            if let Failure::Redirect(to) = &failure {
                params.push(("to", to));
            }
            params.push(("server", &origin));
            give_up(&app, attempt, &params);
        }
    }
}

fn on_menu_event(app: &AppHandle, id: &str) {
    let Some(state) = app.try_state::<Arc<AppState>>() else {
        return;
    };
    let Ok(window) = main_window(app) else {
        return;
    };
    let result = match id {
        MENU_CHANGE_SERVER => {
            // The user takes over: a running connection attempt must not pull them back.
            state.connect.finish_any();
            match state.server() {
                Some(server) => {
                    window.navigate(state.setup_url(&[("server", &origin_string(&server))]))
                }
                None => window.navigate(state.setup_url(&[])),
            }
        }
        MENU_RELOAD => window.reload(),
        _ => Ok(()),
    };
    if let Err(e) = result {
        eprintln!("pids-desktop: menu action {id} failed: {e}");
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let change = MenuItem::with_id(
        app,
        MENU_CHANGE_SERVER,
        "Change server...",
        true,
        Some("CmdOrCtrl+Shift+S"),
    )?;
    let reload = MenuItem::with_id(app, MENU_RELOAD, "Reload", true, Some("CmdOrCtrl+R"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = PredefinedMenuItem::quit(app, None)?;
    let submenu = Submenu::with_items(app, "PIDS", true, &[&change, &reload, &separator, &quit])?;
    Menu::with_items(app, &[&submenu])
}

/// Starts the Tauri application.
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![connect_server])
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let saved = config::load(&config_dir).server_url();
            let state = Arc::new(AppState {
                config_dir,
                local_base: app_local_base(),
                server: Mutex::new(saved.clone()),
                connect: ConnectWatch::default(),
                browser_limit: RateLimit::new(),
            });
            app.manage(state.clone());

            app.set_menu(build_menu(app.handle())?)?;
            app.on_menu_event(|app, event| on_menu_event(app, event.id().as_ref()));

            let initial = match &saved {
                Some(server) => state.setup_url(&[("connecting", &origin_string(server))]),
                None => state.setup_url(&[]),
            };
            let nav_state = state.clone();
            let nav_app = app.handle().clone();
            let load_state = state.clone();
            let window_state = state.clone();
            let download_state = state.clone();
            WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::External(initial))
                .title("PIDS")
                .inner_size(1200.0, 800.0)
                .min_inner_size(480.0, 420.0)
                .on_navigation(move |url| {
                    let allowed =
                        is_allowed(url, &nav_state.local_base, nav_state.server().as_ref());
                    if !allowed {
                        eprintln!(
                            "pids-desktop: navigation to {} denied",
                            url.origin().ascii_serialization()
                        );
                        external::open_in_browser(url, &nav_state.browser_limit);
                        // While the saved server is still loading, a denied navigation is
                        // most likely its redirect: tell the user instead of hanging.
                        if nav_state.connect.finish_any() {
                            let app = nav_app.clone();
                            let state = nav_state.clone();
                            let target = describe_target(url);
                            tauri::async_runtime::spawn(async move {
                                let server = state
                                    .server()
                                    .map(|s| origin_string(&s))
                                    .unwrap_or_default();
                                back_to_setup(
                                    &app,
                                    &state,
                                    &[("error", "redirect"), ("to", &target), ("server", &server)],
                                );
                            });
                        }
                    }
                    allowed
                })
                // The server's page loaded: the attempt is over, the timeout must not fire.
                .on_page_load(move |_, payload| {
                    if payload.event() == PageLoadEvent::Finished
                        && load_state
                            .server()
                            .is_some_and(|s| same_origin(payload.url(), &s))
                    {
                        load_state.connect.finish_any();
                    }
                })
                // Links that open a new window (target=_blank, window.open) are refused
                // inside the app; plain http(s) ones open in the system browser. A link to
                // the saved server itself is not sent there: the browser has no session.
                .on_new_window(move |url, _| {
                    let own = window_state
                        .server()
                        .is_some_and(|s| same_origin(&url, &s) || is_blob_of(&url, &s));
                    if own {
                        eprintln!("pids-desktop: new window for the server's own page denied");
                    } else {
                        external::open_in_browser(&url, &window_state.browser_limit);
                    }
                    NewWindowResponse::Deny
                })
                // Saved files (BibTeX export): from the saved server or its blob: URLs only,
                // into the downloads folder the web view chose.
                .on_download(move |_, event| match event {
                    DownloadEvent::Requested { url, destination } => {
                        let allowed = is_allowed_download(&url, download_state.server().as_ref())
                            && is_safe_destination(destination);
                        if allowed {
                            eprintln!("pids-desktop: saving to {}", destination.display());
                        } else {
                            eprintln!(
                                "pids-desktop: download from {} denied",
                                describe_target(&url)
                            );
                        }
                        allowed
                    }
                    DownloadEvent::Finished { success, .. } => {
                        if !success {
                            eprintln!("pids-desktop: the download did not finish");
                        }
                        true
                    }
                    _ => true,
                })
                .build()?;

            if let Some(server) = saved {
                tauri::async_runtime::spawn(open_saved_server(app.handle().clone(), state, server));
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running PIDS desktop");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn navigation_is_limited_to_local_and_saved_server() {
        let local = u("tauri://localhost/");
        let server = u("http://192.168.1.20:8080");
        let allowed = |s: &str, srv: Option<&Url>| is_allowed(&u(s), &local, srv);
        assert!(allowed("tauri://localhost/index.html?x=1", None));
        assert!(allowed("http://192.168.1.20:8080/some/page", Some(&server)));
        assert!(!allowed("http://192.168.1.20:8080/", None));
        assert!(!allowed("http://192.168.1.20:8081/", Some(&server)));
        assert!(!allowed("https://192.168.1.20:8080/", Some(&server)));
        assert!(!allowed("http://evil.example/", Some(&server)));
        assert!(!allowed("http://192.168.1.20.evil.example/", Some(&server)));
        assert!(!allowed("file:///etc/passwd", Some(&server)));
        assert!(!allowed("javascript:alert(1)", Some(&server)));
        assert!(!allowed("about:blank", Some(&server)));
        assert!(!allowed("data:text/html,x", Some(&server)));
    }

    #[test]
    fn blob_urls_of_the_saved_server_may_be_visited() {
        let local = u("tauri://localhost/");
        let server = u("http://192.168.1.20:8760");
        let allowed = |s: &str, srv: Option<&Url>| is_allowed(&u(s), &local, srv);
        assert!(allowed(
            "blob:http://192.168.1.20:8760/3f6c1d1e-0b6a-4c7e-9a52-1f2e3d4c5b6a",
            Some(&server)
        ));
        // Another origin, another scheme, no saved server, or tricks in the inner URL.
        for s in [
            "blob:http://192.168.1.20:8761/id",
            "blob:https://192.168.1.20:8760/id",
            "blob:http://evil.example/id",
            "blob:http://192.168.1.20:8760@evil.example/id",
            "blob:http://user@192.168.1.20:8760/id",
            "blob:null/id",
            "blob:file:///etc/passwd",
            "blob:javascript:alert(1)",
            "blob:",
        ] {
            assert!(!allowed(s, Some(&server)), "{s}");
        }
        assert!(!allowed("blob:http://192.168.1.20:8760/id", None));
    }

    #[test]
    fn downloads_come_only_from_the_saved_server() {
        let server = u("http://192.168.1.20:8760");
        let ok = |s: &str, srv: Option<&Url>| is_allowed_download(&u(s), srv);
        assert!(ok(
            "http://192.168.1.20:8760/api/bibtex?id=a",
            Some(&server)
        ));
        assert!(ok("blob:http://192.168.1.20:8760/id", Some(&server)));
        assert!(!ok("http://192.168.1.20:8760/api/bibtex", None));
        assert!(!ok("https://arxiv.org/pdf/1706.03762", Some(&server)));
        assert!(!ok("blob:https://arxiv.org/id", Some(&server)));
        assert!(!ok("data:text/plain,x", Some(&server)));
        assert!(!ok("file:///etc/passwd", Some(&server)));
        assert!(!ok("tauri://localhost/index.html", Some(&server)));
    }

    #[test]
    fn download_targets_cannot_climb_out() {
        assert!(is_safe_destination(Path::new(
            "/home/a/Downloads/paper.bib"
        )));
        assert!(is_safe_destination(Path::new("/home/a/Downloads/a..b.bib")));
        assert!(!is_safe_destination(Path::new(
            "/home/a/Downloads/../.ssh/x"
        )));
        assert!(!is_safe_destination(Path::new("paper.bib")));
        assert!(!is_safe_destination(Path::new("../paper.bib")));
    }

    #[test]
    fn setup_url_carries_query() {
        let base = u("tauri://localhost/");
        assert_eq!(
            setup_url(&base, &[]).as_str(),
            "tauri://localhost/index.html"
        );
        let url = setup_url(
            &base,
            &[("error", "unreachable"), ("server", "http://a.lan:80")],
        );
        assert_eq!(url.path(), "/index.html");
        let pairs: Vec<_> = url
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        assert_eq!(
            pairs[1],
            ("server".to_string(), "http://a.lan:80".to_string())
        );
    }
}
