//! Muster for macOS: a menu bar app that runs `muster broker` (and one local worker) and shows
//! the broker's own website in a window. No second UI: the only local page is first-run setup.

mod supervisor;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use supervisor::{Options, Running, Supervisor};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const SETUP_URL: &str = "tauri://localhost/index.html";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Settings {
    data: PathBuf,
    worker_folder: Option<PathBuf>,
}

struct Shared {
    sup: Mutex<Supervisor>,
    settings: Mutex<Option<Settings>>,
    settings_file: PathBuf,
    errors: Mutex<Vec<String>>,
    starting: AtomicBool,
    /// The broker's port once it answers; 0 when stopped. Read by the navigation filter.
    port: Arc<AtomicU16>,
    /// `--smoke`: quit once healthy.
    smoke: bool,
    /// `--smoke` or `--settings`: vault key in a file, window hidden, settings never saved.
    test: bool,
}

/// How the app was started. The two test modes never touch the person's own settings.
enum Mode {
    Normal,
    /// `--smoke <data>`: start, check health, quit.
    Smoke(PathBuf),
    /// `--settings <file>`: these settings (cargo xtask e2e).
    Settings(PathBuf),
}

type State<'a> = tauri::State<'a, Arc<Shared>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Serialize)]
struct StatusView {
    first_launch: bool,
    data: PathBuf,
    worker_folder: Option<PathBuf>,
    starting: bool,
    port: Option<u16>,
    errors: Vec<String>,
}

#[tauri::command]
fn status(s: State<'_>) -> StatusView {
    let settings = lock(&s.settings).clone();
    // Never the supervisor's lock: a start holds it for seconds and this runs on the UI thread.
    let port = Some(s.port.load(Ordering::SeqCst)).filter(|p| *p != 0);
    StatusView {
        first_launch: settings.is_none(),
        data: settings
            .as_ref()
            .map(|x| x.data.clone())
            .unwrap_or_else(default_data),
        worker_folder: settings.and_then(|x| x.worker_folder),
        starting: s.starting.load(Ordering::SeqCst),
        port,
        errors: lock(&s.errors).clone(),
    }
}

/// The macOS folder picker, through AppleScript: no extra plugin.
#[tauri::command]
async fn choose_folder(prompt: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let script = format!(
            "POSIX path of (choose folder with prompt {})",
            serde_json::to_string(&prompt).unwrap_or_else(|_| "\"\"".into())
        );
        let out = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .ok()?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !path.is_empty()).then_some(path)
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn start(app: AppHandle, s: State<'_>, data: String, worker_folder: Option<String>) {
    let settings = Settings {
        data: PathBuf::from(data),
        worker_folder: worker_folder.filter(|f| !f.is_empty()).map(PathBuf::from),
    };
    if !s.test
        && let Some(dir) = s.settings_file.parent()
    {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(json) = serde_json::to_vec_pretty(&settings) {
            let _ = std::fs::write(&s.settings_file, json);
        }
    }
    *lock(&s.settings) = Some(settings);
    start_in_background(&app, Arc::clone(&s));
}

fn default_data() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library/Application Support/Muster")
}

/// Start on a thread (doctor and the health wait take seconds). The setup page polls `status`
/// and opens the broker's website once a port is there.
fn start_in_background(app: &AppHandle, s: Arc<Shared>) {
    let Some(settings) = lock(&s.settings).clone() else {
        return;
    };
    if s.starting.swap(true, Ordering::SeqCst) {
        return;
    }
    lock(&s.errors).clear();
    let app = app.clone();
    std::thread::spawn(move || {
        let opts = Options {
            data: settings.data,
            worker_folder: settings.worker_folder,
            vault_key_file: s.test,
        };
        let result = lock(&s.sup).start(&opts);
        match result {
            Ok(port) => s.port.store(port, Ordering::SeqCst),
            Err(lines) => *lock(&s.errors) = lines,
        }
        s.starting.store(false, Ordering::SeqCst);
        if s.smoke {
            smoke_finish(&app, &s);
        }
    });
}

/// `--smoke`: the health check must pass, then quit through the same path as the menu.
fn smoke_finish(app: &AppHandle, s: &Shared) {
    let port = s.port.load(Ordering::SeqCst);
    match supervisor::health(port) {
        Some(_) if port != 0 => {
            println!("smoke: healthy on {port}");
            quit(app, s);
        }
        _ => {
            eprintln!("smoke: not healthy: {:?}", lock(&s.errors));
            lock(&s.sup).stop();
            app.exit(1);
        }
    }
}

fn stop(app: &AppHandle, s: &Shared) {
    lock(&s.sup).stop();
    s.port.store(0, Ordering::SeqCst);
    show_setup(app);
}

fn quit(app: &AppHandle, s: &Shared) {
    lock(&s.sup).stop();
    s.port.store(0, Ordering::SeqCst);
    app.exit(0);
}

fn show_setup(app: &AppHandle) {
    if let (Some(w), Ok(url)) = (app.get_webview_window("main"), SETUP_URL.parse()) {
        let _ = w.navigate(url);
    }
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The window may show our setup page, the broker's website, and GitHub (sign-in and App
/// creation come back to the broker). Everything else opens in the person's browser.
fn allowed_here(url: &Url, port: u16) -> bool {
    match url.scheme() {
        "tauri" => true,
        "http" => {
            matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
                && url.port() == Some(port)
                && port != 0
        }
        "https" => url.host_str() == Some("github.com"),
        _ => false,
    }
}

fn open_in_browser(url: &Url) {
    if matches!(url.scheme(), "http" | "https") {
        let _ = std::process::Command::new("open").arg(url.as_str()).spawn();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        let i = args.iter().position(|a| a == flag)?;
        Some(args.get(i + 1).map(PathBuf::from))
    };
    let mode = match (value("--smoke"), value("--settings")) {
        (Some(dir), _) => {
            Mode::Smoke(dir.unwrap_or_else(|| std::env::temp_dir().join("muster-app-smoke")))
        }
        (None, Some(Some(file))) => Mode::Settings(file),
        (None, Some(None)) => {
            eprintln!("muster-app: --settings needs a file");
            std::process::exit(2);
        }
        (None, None) => Mode::Normal,
    };
    if let Err(e) = run(mode) {
        eprintln!("muster-app: {e}");
        std::process::exit(1);
    }
}

fn run(mode: Mode) -> tauri::Result<()> {
    let muster = std::env::var_os("MUSTER_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(|d| d.join("muster")))
                .unwrap_or_else(|| PathBuf::from("muster"))
        });
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![status, choose_folder, start])
        .setup(move |app| {
            let handle = app.handle().clone();
            let settings_file = match &mode {
                Mode::Smoke(dir) => dir.join("app-settings.json"),
                Mode::Settings(file) => file.clone(),
                Mode::Normal => app.path().app_config_dir()?.join("settings.json"),
            };
            let settings = match &mode {
                Mode::Smoke(dir) => Some(Settings {
                    data: dir.clone(),
                    worker_folder: None,
                }),
                _ => std::fs::read(&settings_file)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok()),
            };
            let test = !matches!(mode, Mode::Normal);
            let shared = Arc::new(Shared {
                sup: Mutex::new(Supervisor::new(muster.clone(), supervisor::login_path())),
                settings: Mutex::new(settings),
                settings_file,
                errors: Mutex::new(Vec::new()),
                starting: AtomicBool::new(false),
                port: Arc::new(AtomicU16::new(0)),
                smoke: matches!(mode, Mode::Smoke(_)),
                test,
            });
            app.manage(Arc::clone(&shared));

            let nav_port = Arc::clone(&shared.port);
            let new_port = Arc::clone(&shared.port);
            let nav_app = handle.clone();
            let window =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title("Muster")
                    .inner_size(1280.0, 820.0)
                    .min_inner_size(720.0, 480.0)
                    .visible(!test)
                    .on_navigation(move |url| {
                        let ok = allowed_here(url, nav_port.load(Ordering::SeqCst));
                        if !ok {
                            open_in_browser(url);
                        }
                        ok
                    })
                    .on_new_window(move |url, _| {
                        // A link with target=_blank: the broker's own pages stay in this window.
                        if allowed_here(&url, new_port.load(Ordering::SeqCst))
                            && url.scheme() == "http"
                        {
                            if let Some(w) = nav_app.get_webview_window("main") {
                                let _ = w.navigate(url);
                            }
                        } else {
                            open_in_browser(&url);
                        }
                        NewWindowResponse::Deny
                    })
                    .build()?;
            // Closing the window keeps Muster in the menu bar.
            let w = window.clone();
            window.on_window_event(move |e| {
                if let WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    let _ = w.hide();
                }
            });

            let open = MenuItem::with_id(app, "open", "Open Muster", true, None::<&str>)?;
            let state = MenuItem::with_id(app, "state", "Stopped", false, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Start", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Muster", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &state, &toggle, &sep, &quit_item])?;
            let tray_shared = Arc::clone(&shared);
            TrayIconBuilder::with_id("muster")
                .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .icon_as_template(true)
                .tooltip("Muster")
                .menu(&menu)
                .on_menu_event(move |app, ev| {
                    let s = Arc::clone(&tray_shared);
                    match ev.id().as_ref() {
                        "open" => show_window(app),
                        "toggle" if s.starting.load(Ordering::SeqCst) => {}
                        "toggle" => {
                            let ours = matches!(
                                lock(&s.sup).running(),
                                Running::Broker { ours: true, .. }
                            );
                            if ours {
                                let app = app.clone();
                                std::thread::spawn(move || stop(&app, &s));
                            } else {
                                start_in_background(app, s);
                                show_window(app);
                            }
                        }
                        "quit" => {
                            let app = app.clone();
                            std::thread::spawn(move || quit(&app, &s));
                        }
                        _ => {}
                    }
                })
                .build(app)?;

            // The menu bar status, every two seconds.
            let poll = Arc::clone(&shared);
            let poll_app = handle.clone();
            std::thread::spawn(move || {
                loop {
                    let running = {
                        let mut sup = lock(&poll.sup);
                        sup.refresh();
                        sup.running()
                    };
                    let (text, toggle_text, can_toggle) = match running {
                        Running::Broker { port, ours } => {
                            let n = supervisor::health(port).unwrap_or(0);
                            let workers = if n == 1 {
                                "1 worker".into()
                            } else {
                                format!("{n} workers")
                            };
                            let by = if ours { "" } else { ", started elsewhere" };
                            (format!("Running on {port} · {workers}{by}"), "Stop", ours)
                        }
                        Running::Stopped => {
                            let was = poll.port.swap(0, Ordering::SeqCst);
                            if was != 0 {
                                show_setup(&poll_app);
                            }
                            let label = if poll.starting.load(Ordering::SeqCst) {
                                "Starting…"
                            } else {
                                "Stopped"
                            };
                            (label.to_string(), "Start", true)
                        }
                    };
                    let _ = state.set_text(text);
                    let _ = toggle.set_text(toggle_text);
                    let _ = toggle.set_enabled(can_toggle);
                    std::thread::sleep(Duration::from_secs(2));
                }
            });

            // SIGTERM (Activity Monitor, `kill`) and SIGINT quit like the menu, so children stop.
            let sig = Arc::clone(&shared);
            let sig_app = handle.clone();
            tauri::async_runtime::spawn(async move {
                use tokio::signal::unix::{SignalKind, signal};
                let (Ok(mut term), Ok(mut int)) = (
                    signal(SignalKind::terminate()),
                    signal(SignalKind::interrupt()),
                ) else {
                    return;
                };
                tokio::select! {
                    _ = term.recv() => {}
                    _ = int.recv() => {}
                }
                std::thread::spawn(move || quit(&sig_app, &sig));
            });

            if lock(&shared.settings).is_some() {
                start_in_background(&handle, shared);
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(|app, ev| match ev {
        RunEvent::Reopen { .. } => show_window(app),
        RunEvent::Exit => {
            if let Some(s) = app.try_state::<Arc<Shared>>() {
                lock(&s.sup).stop();
            }
        }
        _ => {}
    });
    Ok(())
}
