mod accounts;
mod jobs;
mod probe;
mod setup;
mod spotify;
mod store;
mod tools;
mod update;

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use jobs::{Job, NewJob};
use store::{HistoryItem, Settings, Store};

pub struct AppState {
    pub jobs: Mutex<Vec<Job>>,
    pub pids: Mutex<HashMap<String, u32>>,
    pub canceled: Mutex<HashSet<String>>,
    pub settings: Mutex<Settings>,
    pub history: Mutex<Vec<HistoryItem>>,
    pub store: Store,
}

// ───────────────────────────── commands ─────────────────────────────

#[derive(Serialize)]
struct EngineInfo {
    name: String,
    found: bool,
    path: String,
    version: String,
}

async fn version_of(name: &str, arg: &str) -> String {
    let Ok(Ok(out)) = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        tools::cmd(name).arg(arg).output(),
    )
    .await
    else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let first = text.lines().next().unwrap_or("").trim().to_string();
    if name == "ffmpeg" {
        first
            .split_whitespace()
            .nth(2)
            .unwrap_or("")
            .chars()
            .take(24)
            .collect()
    } else {
        first.chars().take(40).collect()
    }
}

#[tauri::command]
async fn engines() -> Vec<EngineInfo> {
    let list = [
        ("yt-dlp", "--version"),
        ("gallery-dl", "--version"),
        ("ffmpeg", "-version"),
        ("deno", "--version"),
    ];
    let mut out = Vec::new();
    for (name, arg) in list {
        let path = tools::find(name);
        let version = if path.is_some() {
            version_of(name, arg).await
        } else {
            String::new()
        };
        out.push(EngineInfo {
            name: name.into(),
            found: path.is_some(),
            path: path
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            version,
        });
    }
    out
}

#[tauri::command]
async fn install_engines(app: AppHandle) -> Vec<String> {
    setup::ensure(app).await;
    setup::missing().into_iter().map(String::from).collect()
}

#[tauri::command]
fn setup_busy() -> bool {
    setup::BUSY.load(std::sync::atomic::Ordering::SeqCst)
}

#[tauri::command]
async fn update_engines() -> Result<String, String> {
    let mut report = Vec::new();
    if tools::find("yt-dlp").is_some() {
        let out = tools::cmd("yt-dlp")
            .args(["-U"])
            .output()
            .await
            .map_err(|e| e.to_string())?;
        let t = String::from_utf8_lossy(&out.stdout).to_string()
            + &String::from_utf8_lossy(&out.stderr);
        report.push(if t.contains("up to date") {
            "yt-dlp is up to date".to_string()
        } else if t.contains("Updated yt-dlp") {
            "yt-dlp updated".to_string()
        } else {
            format!("yt-dlp: {}", t.lines().last().unwrap_or("").trim())
        });
    }
    if let Some(g) = tools::find("gallery-dl") {
        let standalone = g.starts_with(tools::engines_dir());
        let out = if standalone {
            tools::cmd("gallery-dl").arg("-U").output().await
        } else {
            tools::cmd("python")
                .args([
                    "-m",
                    "pip",
                    "install",
                    "--upgrade",
                    "--quiet",
                    "--disable-pip-version-check",
                    "gallery-dl",
                ])
                .output()
                .await
        };
        report.push(match out {
            Ok(o) if o.status.success() => "gallery-dl is up to date".into(),
            _ => "gallery-dl could not be updated".into(),
        });
    }
    Ok(report.join(" · "))
}

#[tauri::command]
async fn accounts_status(app: AppHandle) -> Vec<accounts::Account> {
    accounts::status(app).await
}

#[tauri::command]
async fn connect_account(app: AppHandle, id: String) -> Result<(), String> {
    accounts::connect(app, id).await
}

#[tauri::command]
async fn disconnect_account(app: AppHandle, id: String) -> Vec<accounts::Account> {
    accounts::disconnect(app, id).await
}

#[tauri::command]
fn get_settings(state: tauri::State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: tauri::State<AppState>, settings: Settings) -> Settings {
    let mut s = settings;
    s.concurrency = s.concurrency.clamp(1, 6);
    state.store.save_settings(&s);
    *state.settings.lock().unwrap() = s.clone();
    jobs::schedule(&app);
    s
}

#[tauri::command]
async fn probe(state: tauri::State<'_, AppState>, url: String) -> Result<probe::ProbeInfo, String> {
    let s = state.settings.lock().unwrap().clone();
    let url = url.trim().to_string();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("That doesn't look like a link. Links start with https://".into());
    }
    let url = accounts::resolve(&url).await;
    probe::probe(&url, &s).await
}

#[tauri::command]
fn enqueue(app: AppHandle, jobs: Vec<NewJob>) -> Vec<Job> {
    jobs.into_iter()
        .filter(|j| !j.url.trim().is_empty())
        .map(|j| jobs::create(&app, j))
        .collect()
}

#[tauri::command]
fn list_jobs(state: tauri::State<AppState>) -> Vec<Job> {
    state.jobs.lock().unwrap().clone()
}

#[tauri::command]
async fn cancel_job(app: AppHandle, id: String) {
    jobs::cancel(&app, &id).await;
}

#[tauri::command]
fn retry_job(app: AppHandle, id: String) {
    jobs::update(&app, &id, |j| {
        if j.status == "error" || j.status == "canceled" {
            j.status = "queued".into();
            j.progress = 0.0;
            j.error.clear();
            j.message = "Waiting in queue".into();
        }
    });
    jobs::schedule(&app);
}

fn emit_jobs(app: &AppHandle) {
    let list = app.state::<AppState>().jobs.lock().unwrap().clone();
    let _ = app.emit("jobs", &list);
}

#[tauri::command]
fn remove_job(app: AppHandle, state: tauri::State<AppState>, id: String) {
    state
        .jobs
        .lock()
        .unwrap()
        .retain(|j| j.id != id || j.status == "running");
    emit_jobs(&app);
}

#[tauri::command]
fn clear_finished(app: AppHandle, state: tauri::State<AppState>) {
    state
        .jobs
        .lock()
        .unwrap()
        .retain(|j| j.status == "running" || j.status == "queued");
    emit_jobs(&app);
}

#[tauri::command]
fn get_history(state: tauri::State<AppState>) -> Vec<HistoryItem> {
    state.history.lock().unwrap().clone()
}

#[tauri::command]
fn remove_history(app: AppHandle, state: tauri::State<AppState>, id: Option<String>) {
    let snap = {
        let mut h = state.history.lock().unwrap();
        match id {
            Some(id) => h.retain(|x| x.id != id),
            None => h.clear(),
        }
        h.clone()
    };
    state.store.save_history(&snap);
    let _ = app.emit("history", &snap);
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    if !std::path::Path::new(&path).exists() {
        return Err("This file was moved or deleted".into());
    }
    tools::reveal(&path);
    Ok(())
}

#[tauri::command]
fn open_file(path: String) -> Result<(), String> {
    if !std::path::Path::new(&path).exists() {
        return Err("This file was moved or deleted".into());
    }
    std::process::Command::new("explorer.exe")
        .arg(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose where downloads are saved")
        .pick_folder(move |p| {
            let _ = tx.send(p.map(|p| p.to_string()));
        });
    rx.await.ok().flatten()
}

#[tauri::command]
async fn pick_file(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose a cookies.txt file")
        .add_filter("Cookies", &["txt"])
        .pick_file(move |p| {
            let _ = tx.send(p.map(|p| p.to_string()));
        });
    rx.await.ok().flatten()
}

#[tauri::command]
fn read_clipboard(app: AppHandle) -> String {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().read_text().unwrap_or_default()
}

#[tauri::command]
async fn pick_media(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose a video or audio file")
        .add_filter(
            "Media",
            &[
                "mp4", "mkv", "webm", "mov", "avi", "m4v", "flv", "wmv", "mp3", "m4a", "wav",
                "flac", "ogg", "opus", "aac",
            ],
        )
        .pick_file(move |p| {
            let _ = tx.send(p.map(|p| p.to_string()));
        });
    rx.await.ok().flatten()
}

#[tauri::command]
async fn check_update(app: AppHandle, notify: bool) -> Option<update::Update> {
    let u = update::check(&app).await?;
    if notify {
        use tauri_plugin_notification::NotificationExt;
        let _ = app
            .notification()
            .builder()
            .title(format!("Solis Reaper {} is out", u.version))
            .body("Open the app to update in one click.")
            .show();
    }
    Some(u)
}

#[tauri::command]
async fn install_update(app: AppHandle, url: String) -> Result<(), String> {
    update::install(app, url).await
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
async fn set_mini(app: AppHandle, on: bool) {
    show_mini(&app, on);
}

#[tauri::command]
fn win_action(app: AppHandle, window: tauri::WebviewWindow, action: String) {
    match action.as_str() {
        "minimize" => {
            let _ = window.minimize();
        }
        "maximize" => {
            if window.is_maximized().unwrap_or(false) {
                let _ = window.unmaximize();
            } else {
                let _ = window.maximize();
            }
        }
        "close" => {
            let to_tray = app
                .state::<AppState>()
                .settings
                .lock()
                .unwrap()
                .close_to_tray;
            if window.label() == "mini" || to_tray {
                let _ = window.hide();
            } else {
                app.exit(0);
            }
        }
        "quit" => app.exit(0),
        _ => {}
    }
}

// ───────────────────────────── windows & tray ─────────────────────────────

fn show_main(app: &AppHandle) {
    if let Some(m) = app.get_webview_window("mini") {
        let _ = m.hide();
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn show_mini(app: &AppHandle, on: bool) {
    if !on {
        show_main(app);
        return;
    }
    let mini = match app.get_webview_window("mini") {
        Some(w) => w,
        None => {
            let Ok(w) = WebviewWindowBuilder::new(app, "mini", WebviewUrl::App("/".into()))
                .title("Solis Reaper mini")
                .inner_size(380.0, 156.0)
                .resizable(false)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .transparent(true)
                .shadow(false)
                .visible(false)
                .build()
            else {
                return;
            };
            // bottom-right of the primary screen, above the taskbar
            if let Ok(Some(mon)) = w.primary_monitor() {
                let sf = mon.scale_factor();
                let size = mon.size().to_logical::<f64>(sf);
                let pos = mon.position().to_logical::<f64>(sf);
                let _ = w.set_position(tauri::LogicalPosition::new(
                    pos.x + size.width - 380.0 - 18.0,
                    pos.y + size.height - 156.0 - 64.0,
                ));
            }
            w
        }
    };
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }
    let _ = mini.show();
    let _ = mini.set_focus();
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Solis Reaper", true, None::<&str>)?;
    let mini = MenuItem::with_id(app, "mini", "Mini window", true, None::<&str>)?;
    let folder = MenuItem::with_id(app, "folder", "Open downloads folder", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &mini, &folder, &sep, &quit])?;

    let mut b = TrayIconBuilder::with_id("solis-reaper")
        .tooltip("Solis Reaper")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "mini" => show_mini(app, true),
            "folder" => {
                let dir = app
                    .state::<AppState>()
                    .settings
                    .lock()
                    .unwrap()
                    .save_dir
                    .clone();
                let _ = std::fs::create_dir_all(&dir);
                tools::reveal(&dir);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            engines,
            accounts_status,
            connect_account,
            disconnect_account,
            install_engines,
            setup_busy,
            update_engines,
            get_settings,
            save_settings,
            probe,
            enqueue,
            list_jobs,
            cancel_job,
            retry_job,
            remove_job,
            clear_finished,
            get_history,
            remove_history,
            reveal,
            open_file,
            pick_folder,
            pick_file,
            read_clipboard,
            pick_media,
            check_update,
            install_update,
            app_version,
            set_mini,
            win_action
        ])
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("solis-reaper"));
            let store = Store::new(dir);
            let settings = store.load_settings();
            let history = store.load_history();
            app.manage(AppState {
                jobs: Mutex::new(Vec::new()),
                pids: Mutex::new(HashMap::new()),
                canceled: Mutex::new(HashSet::new()),
                settings: Mutex::new(settings),
                history: Mutex::new(history),
                store,
            });
            build_tray(app.handle())?;
            if !setup::missing().is_empty() {
                let h = app.handle().clone();
                tauri::async_runtime::spawn(async move { setup::ensure(h).await });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let to_tray = app
                    .state::<AppState>()
                    .settings
                    .lock()
                    .unwrap()
                    .close_to_tray;
                if window.label() == "mini" || to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to start Solis Reaper")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // stop any engine still running
                let pids: Vec<u32> = app
                    .state::<AppState>()
                    .pids
                    .lock()
                    .unwrap()
                    .values()
                    .copied()
                    .collect();
                for pid in pids {
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid.to_string(), "/T", "/F"])
                        .creation_flags_hidden()
                        .status();
                }
            }
        });
}

trait HiddenExt {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}
impl HiddenExt for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(0x0800_0000);
        }
        self
    }
}
