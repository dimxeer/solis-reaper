//! Locating the helper engines (yt-dlp, gallery-dl, ffmpeg, aria2c, deno)
//! and spawning them without console windows.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Where first-run setup puts the engines (%APPDATA%\\com.dimxeer.solisreaper\\engines).
pub fn engines_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| exe_dir());
    base.join("com.dimxeer.solisreaper").join("engines")
}

/// Folders searched for engines, in priority order.
pub fn search_dirs() -> &'static Vec<PathBuf> {
    static DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let mut dirs = Vec::new();
        let exe = exe_dir();
        dirs.push(exe.join("engines"));
        dirs.push(exe.join("bin"));
        dirs.push(exe.clone());
        let own = engines_dir();
        let _ = std::fs::create_dir_all(&own);
        dirs.push(own);
        // When run from inside the source tree, the engines sit a few levels up.
        for anc in exe.ancestors().skip(1).take(6) {
            if anc.join("yt-dlp.exe").is_file() {
                dirs.push(anc.to_path_buf());
                break;
            }
        }
        if let Ok(home) = std::env::var("USERPROFILE") {
            dirs.push(PathBuf::from(&home).join(".deno").join("bin"));
        }
        for var in ["APPDATA", "LOCALAPPDATA"] {
            if let Ok(base) = std::env::var(var) {
                let roots = [
                    PathBuf::from(&base).join("Python"),
                    PathBuf::from(&base).join("Programs").join("Python"),
                ];
                for root in roots {
                    if let Ok(rd) = std::fs::read_dir(&root) {
                        let mut found: Vec<PathBuf> = rd
                            .flatten()
                            .map(|e| e.path().join("Scripts"))
                            .filter(|p| p.is_dir())
                            .collect();
                        found.sort();
                        found.reverse();
                        dirs.extend(found);
                    }
                }
            }
        }
        dirs.retain(|d| d.is_dir());
        dirs.dedup();
        dirs
    })
}

fn path_env() -> String {
    let mut parts: Vec<String> = search_dirs()
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    if let Ok(p) = std::env::var("PATH") {
        parts.push(p);
    }
    parts.join(";")
}

/// Full path of an engine, if it can be found.
pub fn find(name: &str) -> Option<PathBuf> {
    let file = format!("{name}.exe");
    for d in search_dirs() {
        let p = d.join(&file);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for d in path.split(';') {
            let p = Path::new(d).join(&file);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// A hidden-window command for an engine (falls back to the bare name).
pub fn cmd(name: &str) -> Command {
    let program = find(name).unwrap_or_else(|| PathBuf::from(format!("{name}.exe")));
    let mut c = Command::new(program);
    c.env("PATH", path_env())
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// Kill a process tree without flashing a console.
pub async fn kill_tree(pid: u32) {
    let mut c = Command::new("taskkill");
    c.args(["/PID", &pid.to_string(), "/T", "/F"]);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    let _ = c.output().await;
}

/// Open Explorer at a file (selected) or folder.
pub fn reveal(path: &str) {
    use std::os::windows::process::CommandExt;
    let p = Path::new(path);
    let mut c = std::process::Command::new("explorer.exe");
    if p.is_file() {
        // explorer wants  /select,"C:\a b\file"  — Command::arg would quote the whole
        // thing ("/select,C:\a b\file"), which explorer ignores and opens Documents.
        c.raw_arg(format!("/select,\"{}\"", p.display()));
    } else {
        // file gone or renamed: open the nearest folder that still exists
        let dir = p.ancestors().find(|a| a.is_dir()).unwrap_or(p);
        c.raw_arg(format!("\"{}\"", dir.display()));
    }
    let _ = c.spawn();
}
