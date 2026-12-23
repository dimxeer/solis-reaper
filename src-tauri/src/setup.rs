//! First-run setup: fetch the download engines from their official releases
//! into the app's own data folder, so users never have to install anything.

use crate::tools;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub static BUSY: AtomicBool = AtomicBool::new(false);

struct Engine {
    name: &'static str,
    /// tried in order until one works
    urls: &'static [&'static str],
    /// files to take out of a zip (empty = the download is the exe itself)
    from_zip: &'static [&'static str],
    required: bool,
}

/// Smallest first, so links can be read while the big one (ffmpeg) is still coming.
const ENGINES: &[Engine] = &[
    Engine {
        name: "yt-dlp",
        urls: &["https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"],
        from_zip: &[],
        required: true,
    },
    Engine {
        name: "gallery-dl",
        // gallery-dl moved to Codeberg; its GitHub releases no longer carry files.
        urls: &[
            "https://codeberg.org/mikf/gallery-dl/releases/download/latest/gallery-dl.exe",
            "https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_windows.exe",
        ],
        from_zip: &[],
        required: false,
    },
    Engine {
        name: "deno",
        urls: &[
            "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip",
        ],
        from_zip: &["deno.exe"],
        required: false,
    },
    Engine {
        name: "ffmpeg",
        urls: &[
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip",
        ],
        from_zip: &["ffmpeg.exe", "ffprobe.exe"],
        required: true,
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

/// Download one file, reporting megabytes as they arrive. A dropped connection
/// resumes for as long as it keeps moving forward; four tries in a row without
/// new data end it.
async fn fetch(app: &AppHandle, name: &str, url: &str, part: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(part);
    let size = || std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let mut last = String::new();
    let mut have = 0;
    let mut stuck = 0;
    while stuck < 4 {
        let mut child = tools::cmd("curl")
            .args([
                "-L",
                "--fail",
                "--silent",
                "--show-error",
                "--connect-timeout",
                "30",
                // give up on a stalled connection instead of hanging forever
                "--speed-limit",
                "1",
                "--speed-time",
                "45",
                "-C",
                "-",
                "-o",
            ])
            .arg(part)
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|x| x.to_string())?;
        let status = loop {
            tokio::select! {
                s = child.wait() => break s.map_err(|x| x.to_string())?,
                _ = tokio::time::sleep(Duration::from_secs(1)) => {
                    let mb = size() / 1_000_000;
                    emit(app, name, "downloading", format!("Downloading {name}, {mb} MB so far."));
                }
            }
        };
        if status.success() {
            return Ok(());
        }
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            use tokio::io::AsyncReadExt;
            let _ = e.read_to_string(&mut err).await;
        }
        last = err.trim().to_string();
        let now = size();
        stuck = if now > have { 0 } else { stuck + 1 };
        have = now;
        // 22: the server answered with an error page, asking again won't help.
        // 5, 6, 7: no connection at all, so one more try is enough.
        match status.code() {
            Some(22) => break,
            Some(5..=7) if stuck >= 2 => break,
            _ => {}
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let _ = std::fs::remove_file(part);
    Err(last)
}

/// A Wi-Fi login page can answer 200 with HTML; never save that as an engine.
fn is_exe(p: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 2];
    std::fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok()
        && &b == b"MZ"
}

async fn install(app: &AppHandle, e: &Engine, dir: &Path) -> Result<(), String> {
    let mut last = String::new();
    for url in e.urls {
        match install_from(app, e, url, dir).await {
            Ok(()) => return Ok(()),
            Err(x) => last = x,
        }
    }
    Err(last)
}

async fn install_from(app: &AppHandle, e: &Engine, url: &str, dir: &Path) -> Result<(), String> {
    let part = dir.join(format!("{}.download", e.name));
    fetch(app, e.name, url, &part).await?;
    if e.from_zip.is_empty() {
        if !is_exe(&part) {
            let _ = std::fs::remove_file(&part);
            return Err("The download was not a program file".into());
        }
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
            format!("Downloading {}.", e.name),
        );
        match install(&app, e, &dir).await {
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
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Wait only until one engine has arrived (or setup has ended without it).
pub async fn wait_for(name: &str) {
    while BUSY.load(Ordering::SeqCst) && tools::find(name).is_none() {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}
