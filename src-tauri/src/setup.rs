//! First-run setup: fetch the download engines from their official releases
//! into the app's own data folder, so users never have to install anything.

use crate::tools;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter};

pub static BUSY: AtomicBool = AtomicBool::new(false);

struct Engine {
    name: &'static str,
    url: &'static str,
    /// files to take out of a zip (empty = the download is the exe itself)
    from_zip: &'static [&'static str],
    required: bool,
}

const ENGINES: &[Engine] = &[
    Engine {
        name: "yt-dlp",
        url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
        from_zip: &[],
        required: true,
    },
    Engine {
        name: "ffmpeg",
        url: "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip",
        from_zip: &["ffmpeg.exe", "ffprobe.exe"],
        required: true,
    },
    Engine {
        name: "gallery-dl",
        url: "https://github.com/mikf/gallery-dl/releases/latest/download/gallery-dl.exe",
        from_zip: &[],
        required: false,
    },
    Engine {
        name: "deno",
        url: "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip",
        from_zip: &["deno.exe"],
        required: false,
    },
];

#[derive(Clone, Serialize)]
pub struct SetupEvent {
    pub name: String,
    /// downloading | done | error | finished
    pub status: String,
    pub message: String,
}

fn emit(app: &AppHandle, name: &str, status: &str, message: impl Into<String>) {
    let _ = app.emit(
        "setup",
        SetupEvent {
            name: name.into(),
            status: status.into(),
            message: message.into(),
        },
    );
}

pub fn missing() -> Vec<&'static str> {
    ENGINES
        .iter()
        .filter(|e| tools::find(e.name).is_none())
        .map(|e| e.name)
        .collect()
}

fn find_file(dir: &Path, file: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, file) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(file)) {
            return Some(p);
        }
    }
    None
}

async fn install(e: &Engine, dir: &Path) -> Result<(), String> {
    let part = dir.join(format!("{}.download", e.name));
    let out = tools::cmd("curl")
        .args([
            "-L",
            "--fail",
            "--retry",
            "3",
            "--silent",
            "--show-error",
            "-o",
        ])
        .arg(&part)
        .arg(e.url)
        .output()
        .await
        .map_err(|x| x.to_string())?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&part);
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if e.from_zip.is_empty() {
        std::fs::rename(&part, dir.join(format!("{}.exe", e.name))).map_err(|x| x.to_string())?;
        return Ok(());
    }
    let tmp = dir.join(format!("{}-unpack", e.name));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|x| x.to_string())?;
    // Windows 10+ ships bsdtar, which reads zip files.
    let unzip = tools::cmd("tar")
        .arg("-xf")
        .arg(&part)
        .arg("-C")
        .arg(&tmp)
        .output()
        .await
        .map_err(|x| x.to_string())?;
    let result = if unzip.status.success() {
        e.from_zip.iter().try_for_each(|f| {
            let src = find_file(&tmp, f).ok_or(format!("{f} not found in the archive"))?;
            std::fs::rename(&src, dir.join(f))
                .or_else(|_| std::fs::copy(&src, dir.join(f)).map(|_| ()))
                .map_err(|x| x.to_string())
        })
    } else {
        Err("Could not unpack the download".into())
    };
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::remove_file(&part);
    result
}

/// Download every missing engine. Safe to call more than once.
pub async fn ensure(app: AppHandle) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let dir = tools::engines_dir();
    let _ = std::fs::create_dir_all(&dir);
    for e in ENGINES {
        if tools::find(e.name).is_some() {
            continue;
        }
        emit(
            &app,
            e.name,
            "downloading",
            format!("Downloading {}…", e.name),
        );
        match install(e, &dir).await {
            Ok(()) => emit(&app, e.name, "done", format!("{} ready", e.name)),
            Err(err) => emit(
                &app,
                e.name,
                "error",
                if e.required {
                    format!("{} could not be downloaded: {err}", e.name)
                } else {
                    format!("{} (optional) skipped: {err}", e.name)
                },
            ),
        }
    }
    BUSY.store(false, Ordering::SeqCst);
    emit(&app, "", "finished", "");
}

/// Wait for a running setup before starting a download.
pub async fn wait_ready() {
    while BUSY.load(Ordering::SeqCst) {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}
