//! Persistent settings and download history (JSON files in the app data folder).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub save_dir: String,
    /// Site / creator sub-folders, e.g. Instagram/natgeo/…
    pub organize: bool,
    pub concurrency: u32,
    pub video_quality: String,   // best | 2160 | 1440 | 1080 | 720 | 480
    pub video_container: String, // mp4 | mkv | webm
    pub compat_h264: bool,
    pub audio_format: String,    // mp3 | m4a | opus | flac
    pub cookies_browser: String, // none | firefox | chrome | edge | brave | opera | vivaldi
    pub cookie_file: String,
    pub embed_subs: bool,
    pub turbo: bool,
    pub close_to_tray: bool,
    pub notify: bool,
    pub watch_clipboard: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let save_dir = std::env::var("USERPROFILE")
            .map(|h| PathBuf::from(h).join("Downloads").join("Solis Reaper"))
            .unwrap_or_else(|_| PathBuf::from("Downloads"))
            .to_string_lossy()
            .to_string();
        Self {
            save_dir,
            organize: true,
            concurrency: 3,
            video_quality: "best".into(),
            video_container: "mp4".into(),
            compat_h264: true,
            audio_format: "mp3".into(),
            cookies_browser: "none".into(),
            cookie_file: String::new(),
            embed_subs: false,
            turbo: false,
            close_to_tray: true,
            notify: true,
            watch_clipboard: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub path: String,
    pub kind: String,
    pub site: String,
    pub thumbnail: String,
    pub files: u32,
    pub finished_at: u64,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    fn read<T: for<'de> Deserialize<'de> + Default>(&self, name: &str) -> T {
        std::fs::read_to_string(self.dir.join(name))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn write<T: Serialize>(&self, name: &str, value: &T) {
        if let Ok(s) = serde_json::to_string_pretty(value) {
            // write-then-rename so a crash never leaves a half-written file
            let tmp = self.dir.join(format!("{name}.tmp"));
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, self.dir.join(name));
            }
        }
    }

    pub fn load_settings(&self) -> Settings {
        let mut s: Settings = self.read("settings.json");
        s.concurrency = s.concurrency.clamp(1, 6);
        s
    }
    pub fn save_settings(&self, s: &Settings) {
        self.write("settings.json", s)
    }
    pub fn load_history(&self) -> Vec<HistoryItem> {
        self.read("history.json")
    }
    pub fn save_history(&self, h: &[HistoryItem]) {
        self.write("history.json", &h)
    }
}
