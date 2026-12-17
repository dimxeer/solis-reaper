//! Update check against the latest GitHub release (no signing keys needed).
use serde::Serialize;
use tauri::{AppHandle, Emitter};

const REPO: &str = "dimxeer/solis-reaper";

#[derive(Serialize, Clone)]
pub struct Update {
    pub version: String,
    pub current: String,
    pub notes: String,
    pub page: String,
    pub installer: String,
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(['.', '-'])
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

pub async fn check(app: &AppHandle) -> Option<Update> {
    let current = app.package_info().version.to_string();
    let out = crate::tools::cmd("curl")
        .args([
            "-sL",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            "SolisReaper",
            &format!("https://api.github.com/repos/{REPO}/releases/latest"),
        ])
        .output()
        .await
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    if parse(&tag) <= parse(&current) {
        return None;
    }
    let installer = v
        .get("assets")?
        .as_array()?
        .iter()
        .filter_map(|a| a.get("browser_download_url")?.as_str())
        .find(|u| u.ends_with("-setup.exe"))
        .unwrap_or_default()
        .to_string();
    Some(Update {
        version: tag.trim_start_matches('v').to_string(),
        current,
        notes: v
            .get("body")
            .and_then(|b| b.as_str())
            .unwrap_or("")
            .chars()
            .take(600)
            .collect(),
        page: v
            .get("html_url")
            .and_then(|b| b.as_str())
            .unwrap_or("")
            .to_string(),
        installer,
    })
}

/// Download the installer to %TEMP% and run it; the app exits so files can be replaced.
pub async fn install(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) {
        return Err("Unexpected update address".into());
    }
    let dest = std::env::temp_dir().join("SolisReaper-update-setup.exe");
    let _ = app.emit("toast", "Downloading the update…");
    let ok = crate::tools::cmd("curl")
        .args(["-sL", "--fail", "--max-time", "600", "-o"])
        .arg(&dest)
        .arg(&url)
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok || !dest.is_file() {
        return Err("Could not download the update".into());
    }
    std::process::Command::new(&dest)
        .spawn()
        .map_err(|e| format!("Could not start the installer: {e}"))?;
    app.exit(0);
    Ok(())
}
