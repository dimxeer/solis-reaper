//! Download queue: scheduling, engine routing, progress and file naming.

use crate::probe::{cookie_args, friendly_error, gallery_first, site_of};
use crate::store::{HistoryItem, Settings};
use crate::{AppState, spotify, tools};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;

#[derive(Debug, Clone, Deserialize)]
pub struct NewJob {
    pub url: String,
    /// video | audio | image
    pub kind: String,
    pub quality: Option<String>,
    pub playlist: bool,
    pub title: Option<String>,
    pub thumbnail: Option<String>,
    pub count: Option<u32>,
    /// clip | thumbnail | subtitles | to_mp3 | to_mp4 | compress
    #[serde(default)]
    pub tool: Option<String>,
    /// clip range, e.g. "1:20" .. "2:05"
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub target_mb: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: String,
    pub url: String,
    pub title: String,
    pub thumbnail: String,
    pub site: String,
    pub kind: String,
    pub quality: String,
    pub playlist: bool,
    /// queued | running | done | error | canceled
    pub status: String,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub message: String,
    pub engine: String,
    pub output: String,
    pub files: u32,
    pub items_total: u32,
    pub error: String,
    pub created: u64,
    pub tool: String,
    #[serde(skip)]
    pub start: String,
    #[serde(skip)]
    pub end: String,
    #[serde(skip)]
    pub target_mb: u32,
}

struct Outcome {
    path: String,
    files: u32,
    note: String,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, N.fetch_add(1, Ordering::Relaxed))
}

pub fn create(app: &AppHandle, req: NewJob) -> Job {
    let st = app.state::<AppState>();
    let s = st.settings.lock().unwrap().clone();
    let url = req.url.trim().to_string();
    let job = Job {
        id: new_id(),
        site: if !url.starts_with("http") {
            "Your file".into()
        } else if spotify::is_spotify(&url) {
            "Spotify".into()
        } else {
            site_of(&url)
        },
        title: req
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| url.clone()),
        thumbnail: req.thumbnail.unwrap_or_default(),
        kind: req.kind,
        quality: req.quality.unwrap_or(s.video_quality),
        playlist: req.playlist,
        status: "queued".into(),
        progress: 0.0,
        speed: String::new(),
        eta: String::new(),
        message: "Waiting in queue".into(),
        engine: String::new(),
        output: String::new(),
        files: 0,
        items_total: req.count.unwrap_or(0),
        tool: req.tool.unwrap_or_default(),
        start: req.start.unwrap_or_default(),
        end: req.end.unwrap_or_default(),
        target_mb: req.target_mb.unwrap_or(25),
        error: String::new(),
        created: now(),
        url,
    };
    st.jobs.lock().unwrap().push(job.clone());
    let _ = app.emit("job", &job);
    schedule(app);
    job
}

pub fn update(app: &AppHandle, id: &str, f: impl FnOnce(&mut Job)) -> Option<Job> {
    let st = app.state::<AppState>();
    let snap = {
        let mut jobs = st.jobs.lock().unwrap();
        let j = jobs.iter_mut().find(|j| j.id == id)?;
        f(j);
        j.clone()
    };
    let _ = app.emit("job", &snap);
    Some(snap)
}

fn is_canceled(app: &AppHandle, id: &str) -> bool {
    app.state::<AppState>()
        .canceled
        .lock()
        .unwrap()
        .contains(id)
}

/// Start queued jobs while there are free slots.
pub fn schedule(app: &AppHandle) {
    let st = app.state::<AppState>();
    let limit = st.settings.lock().unwrap().concurrency.max(1) as usize;
    let mut to_start = Vec::new();
    {
        let mut jobs = st.jobs.lock().unwrap();
        let mut running = jobs.iter().filter(|j| j.status == "running").count();
        for j in jobs.iter_mut() {
            if running >= limit {
                break;
            }
            if j.status == "queued" {
                j.status = "running".into();
                j.message = "Starting…".into();
                running += 1;
                to_start.push(j.clone());
            }
        }
    }
    for j in to_start {
        let _ = app.emit("job", &j);
        let app = app.clone();
        tauri::async_runtime::spawn(async move { run(app, j.id).await });
    }
}

pub async fn cancel(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    st.canceled.lock().unwrap().insert(id.to_string());
    let pid = st.pids.lock().unwrap().get(id).copied();
    if let Some(pid) = pid {
        tools::kill_tree(pid).await;
    }
    update(app, id, |j| {
        if j.status == "queued" || j.status == "running" {
            j.status = "canceled".into();
            j.message = "Canceled".into();
            j.speed.clear();
            j.eta.clear();
        }
    });
    schedule(app);
}

async fn run(app: AppHandle, id: String) {
    let st = app.state::<AppState>();
    let Some(job) = st.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned() else {
        return;
    };
    let settings = st.settings.lock().unwrap().clone();

    let mut job = job;
    let resolved = crate::accounts::resolve(&job.url).await;
    if resolved != job.url {
        job.url = resolved.clone();
        update(&app, &id, |j| j.url = resolved);
    }
    let result = execute(&app, &job, &settings).await;

    if is_canceled(&app, &id) {
        update(&app, &id, |j| {
            j.status = "canceled".into();
            j.message = "Canceled".into();
            j.speed.clear();
            j.eta.clear();
        });
    } else {
        match result {
            Ok(out) => {
                let done = update(&app, &id, |j| {
                    j.status = "done".into();
                    j.progress = 100.0;
                    j.output = out.path.clone();
                    j.files = out.files;
                    j.speed.clear();
                    j.eta.clear();
                    j.message = if !out.note.is_empty() {
                        out.note.clone()
                    } else if out.files > 1 {
                        format!("{} files saved", out.files)
                    } else {
                        "Saved".into()
                    };
                });
                if let Some(j) = done {
                    finish_history(&app, &j);
                    notify(&app, &settings, "Download complete", &j.title);
                }
            }
            Err(e) => {
                let failed = update(&app, &id, |j| {
                    j.status = "error".into();
                    j.error = e.clone();
                    j.message = e.clone();
                    j.speed.clear();
                    j.eta.clear();
                });
                if let Some(j) = failed {
                    notify(&app, &settings, "Download failed", &j.title);
                }
            }
        }
    }
    st.canceled.lock().unwrap().remove(&id);
    schedule(&app);
}

fn finish_history(app: &AppHandle, j: &Job) {
    let st = app.state::<AppState>();
    let item = HistoryItem {
        id: j.id.clone(),
        title: j.title.clone(),
        url: j.url.clone(),
        path: j.output.clone(),
        kind: j.kind.clone(),
        site: j.site.clone(),
        thumbnail: j.thumbnail.clone(),
        files: j.files,
        finished_at: now(),
    };
    let snapshot = {
        let mut h = st.history.lock().unwrap();
        h.retain(|x| x.id != item.id);
        h.insert(0, item);
        h.truncate(2000);
        h.clone()
    };
    st.store.save_history(&snapshot);
    let _ = app.emit("history", &snapshot);
}

fn notify(app: &AppHandle, s: &Settings, title: &str, body: &str) {
    if !s.notify {
        return;
    }
    let focused = app
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    if focused {
        return;
    }
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

// ───────────────────────────── routing ─────────────────────────────

async fn execute(app: &AppHandle, job: &Job, s: &Settings) -> Result<Outcome, String> {
    if crate::setup::BUSY.load(std::sync::atomic::Ordering::SeqCst) {
        update(app, &job.id, |j| {
            j.message = "Waiting for first-run setup…".into()
        });
        crate::setup::wait_ready().await;
    }
    if tools::find("yt-dlp").is_none() {
        return Err(
            "The download engine is missing. Press Try again at the top of the window, then retry."
                .into(),
        );
    }
    let dir = PathBuf::from(&s.save_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create the save folder: {e}"))?;

    if matches!(job.tool.as_str(), "to_mp3" | "to_mp4" | "compress") {
        return run_file_tool(app, job).await;
    }
    if matches!(job.tool.as_str(), "clip" | "thumbnail" | "subtitles") {
        return run_ytdlp(app, job, s, &dir, &YtOpts::from_job(job, s)).await;
    }
    if spotify::is_spotify(&job.url) {
        return run_spotify(app, job, s, &dir).await;
    }

    let first_error;
    if job.kind == "image" || gallery_first(&job.url) {
        match run_gallery(app, job, s, &dir).await {
            Ok(o) => return Ok(o),
            Err(e) => first_error = e,
        }
        if is_canceled(app, &job.id) {
            return Err("Canceled".into());
        }
        if let Ok(o) = run_ytdlp(app, job, s, &dir, &YtOpts::from_job(job, s)).await {
            return Ok(o);
        }
    } else {
        match run_ytdlp(app, job, s, &dir, &YtOpts::from_job(job, s)).await {
            Ok(o) => return Ok(o),
            Err(e) => first_error = e,
        }
        if is_canceled(app, &job.id) {
            return Err("Canceled".into());
        }
        if let Ok(o) = run_gallery(app, job, s, &dir).await {
            return Ok(o);
        }
    }
    if is_canceled(app, &job.id) {
        return Err("Canceled".into());
    }
    if let Ok(o) = run_page_media(app, job, s, &dir).await {
        return Ok(o);
    }
    Err(first_error)
}

/// Run an engine, feed each stdout line to `on_line`, return (success, stderr tail).
async fn run_proc(
    app: &AppHandle,
    id: &str,
    mut c: Command,
    mut on_line: impl FnMut(&str),
) -> Result<(bool, String), String> {
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c
        .spawn()
        .map_err(|e| format!("Could not start the download engine: {e}"))?;
    let st = app.state::<AppState>();
    if let Some(pid) = child.id() {
        st.pids.lock().unwrap().insert(id.to_string(), pid);
    }
    let stderr = child.stderr.take();
    let err_task = tokio::spawn(async move {
        let mut acc = String::new();
        if let Some(e) = stderr {
            read_lines(e, |l| {
                acc.push_str(l);
                acc.push('\n');
                if acc.len() > 20_000 {
                    let cut = acc
                        .char_indices()
                        .map(|(i, _)| i)
                        .find(|i| *i >= 10_000)
                        .unwrap_or(0);
                    acc.drain(..cut);
                }
            })
            .await;
        }
        acc
    });
    if let Some(out) = child.stdout.take() {
        read_lines(out, |l| on_line(l)).await;
    }
    let status = child.wait().await;
    st.pids.lock().unwrap().remove(id);
    let err = err_task.await.unwrap_or_default();
    Ok((status.map(|s| s.success()).unwrap_or(false), err))
}

/// Line reader that survives invalid UTF-8 and `\r` progress updates.
async fn read_lines<R: AsyncRead + Unpin>(r: R, mut f: impl FnMut(&str)) {
    let mut reader = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&buf);
                for part in text.split('\r') {
                    let t = part.trim();
                    if !t.is_empty() {
                        f(t);
                    }
                }
            }
        }
    }
}

// ───────────────────────────── yt-dlp ─────────────────────────────

struct YtOpts {
    url: String,
    audio: bool,
    quality: String,
    playlist: bool,
    out: String,
    sub_dir: Option<PathBuf>,
    extra: Vec<String>,
    /// overall progress = base + span * item progress
    base: f64,
    span: f64,
    quiet_title: bool,
}

impl YtOpts {
    fn from_job(job: &Job, s: &Settings) -> Self {
        let out = match (s.organize, job.playlist) {
            (true, false) => {
                "%(extractor_key)s/%(uploader,channel,creator,uploader_id|Unknown).70B/%(title).140B [%(id)s].%(ext)s"
            }
            (true, true) => {
                "%(extractor_key)s/%(playlist_title,playlist|Playlist).80B/%(playlist_index)03d %(title).130B [%(id)s].%(ext)s"
            }
            (false, false) => "%(title).150B [%(id)s].%(ext)s",
            (false, true) => {
                "%(playlist_title,playlist|Playlist).80B/%(playlist_index)03d %(title).130B [%(id)s].%(ext)s"
            }
        };
        let mut out = out.to_string();
        let mut extra: Vec<String> = vec![];
        match job.tool.as_str() {
            "clip" => {
                let a = if job.start.trim().is_empty() {
                    "0".to_string()
                } else {
                    job.start.trim().to_string()
                };
                let b = if job.end.trim().is_empty() {
                    "inf".to_string()
                } else {
                    job.end.trim().to_string()
                };
                extra = vec![
                    "--download-sections".into(),
                    format!("*{a}-{b}"),
                    "--force-keyframes-at-cuts".into(),
                ];
                let tag = format!(" clip {}-{}", a.replace(':', "."), b.replace(':', "."));
                out = out.replace(".%(ext)s", &format!("{}.%(ext)s", tmpl_escape(&tag)));
            }
            "thumbnail" => {
                extra = [
                    "--skip-download",
                    "--write-thumbnail",
                    "--convert-thumbnails",
                    "jpg",
                ]
                .map(String::from)
                .to_vec();
            }
            "subtitles" => {
                extra = [
                    "--skip-download",
                    "--write-subs",
                    "--write-auto-subs",
                    "--sub-langs",
                    "en,en-orig,en-US,en-GB,si,ta",
                    "--convert-subs",
                    "srt",
                ]
                .map(String::from)
                .to_vec();
            }
            _ => {}
        }
        Self {
            url: job.url.clone(),
            audio: job.kind == "audio",
            quality: job.quality.clone(),
            playlist: job.playlist,
            out,
            sub_dir: None,
            extra,
            base: 0.0,
            span: 100.0,
            quiet_title: false,
        }
    }
}

fn is_youtube(url: &str) -> bool {
    let u = url.to_lowercase();
    u.contains("youtube.com") || u.contains("youtu.be")
}

fn parse_pct(s: &str) -> Option<f64> {
    s.trim().trim_end_matches('%').trim().parse::<f64>().ok()
}

fn clean_stat(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() || t.contains("Unknown") || t == "NA" || t == "N/A" {
        String::new()
    } else {
        t.to_string()
    }
}

async fn run_ytdlp(
    app: &AppHandle,
    job: &Job,
    s: &Settings,
    dir: &Path,
    o: &YtOpts,
) -> Result<Outcome, String> {
    let base_dir = o.sub_dir.clone().unwrap_or_else(|| dir.to_path_buf());
    let mut c = tools::cmd("yt-dlp");
    c.args([
        "--newline",
        "--progress",
        "--no-overwrites",
        "--no-mtime",
        "--no-warnings",
        "--retries",
        "10",
        "--fragment-retries",
        "10",
        "--socket-timeout",
        "30",
        "--progress-template",
        "download:OMNI|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s",
        "--print",
        "before_dl:OMNITITLE|%(title)s",
        "--print",
        "after_move:OMNIFILE|%(filepath)s",
        "--embed-metadata",
    ]);
    c.arg("-P").arg(&base_dir).arg("-o").arg(&o.out);
    if let Some(ff) = tools::find("ffmpeg").and_then(|p| p.parent().map(Path::to_path_buf)) {
        c.arg("--ffmpeg-location").arg(ff);
    }
    c.args(["--concurrent-fragments", if s.turbo { "16" } else { "4" }]);
    if s.turbo && is_youtube(&o.url) {
        c.args(["--http-chunk-size", "10M"]);
    }
    if !is_youtube(&o.url) {
        c.args(["--impersonate", "chrome"]);
    }
    if o.url.contains("instagram.com") || o.url.contains("threads.") {
        // "Video by user" → first line of the caption (max 80 chars)
        c.args([
            "--parse-metadata",
            r"description:(?s)^\s*(?P<title>[^\r\n]{1,80})",
        ]);
    }
    c.args(cookie_args(s));
    if o.playlist {
        c.args(["--yes-playlist", "--ignore-errors"]);
    } else {
        c.arg("--no-playlist");
    }

    if o.audio {
        let fmt = match s.audio_format.as_str() {
            "m4a" | "opus" | "flac" | "wav" => s.audio_format.as_str(),
            _ => "mp3",
        };
        c.args([
            "-f",
            "ba/b",
            "-x",
            "--audio-format",
            fmt,
            "--audio-quality",
            "0",
        ]);
        if fmt != "wav" {
            c.args(["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
        }
    } else {
        let container = match s.video_container.as_str() {
            "mkv" | "webm" => s.video_container.as_str(),
            _ => "mp4",
        };
        let res = match o.quality.as_str() {
            "2160" | "1440" | "1080" | "720" | "480" | "360" => format!("res:{}", o.quality),
            _ => "res".to_string(),
        };
        let sort = if s.compat_h264 && container == "mp4" {
            format!("{res},vcodec:h264,acodec:aac")
        } else {
            res
        };
        c.args([
            "-f",
            "bv*+ba/b",
            "-S",
            &sort,
            "--merge-output-format",
            container,
        ]);
        if container != "webm" {
            c.arg("--embed-thumbnail");
        }
        if s.embed_subs {
            c.args(["--embed-subs", "--sub-langs", "en.*,si.*,-live_chat"]);
        }
    }
    c.args(&o.extra);
    c.arg("--").arg(&o.url);

    update(app, &job.id, |j| {
        j.engine = "yt-dlp".into();
        j.message = "Connecting…".into();
    });

    let total = job.items_total.max(1) as f64;
    let started = std::time::SystemTime::now();
    let mut files: Vec<String> = Vec::new();
    let mut last_emit = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let (ok, err) = run_proc(app, &job.id, c, |line| {
        if let Some(rest) = line.strip_prefix("OMNI|") {
            let p: Vec<&str> = rest.split('|').collect();
            let pct = p.first().and_then(|x| parse_pct(x)).unwrap_or(0.0);
            if last_emit.elapsed().as_millis() < 120 && pct < 100.0 {
                return;
            }
            last_emit = std::time::Instant::now();
            let item = if o.playlist {
                (files.len() as f64 + pct / 100.0) / total * 100.0
            } else {
                pct
            };
            let overall = (o.base + o.span * item.min(100.0) / 100.0).min(99.0);
            let speed = clean_stat(p.get(1).unwrap_or(&""));
            let eta = clean_stat(p.get(2).unwrap_or(&""));
            let done_items = files.len();
            update(app, &job.id, |j| {
                j.progress = j.progress.max(overall);
                j.speed = speed;
                j.eta = eta;
                j.message = if pct >= 100.0 {
                    "Finishing up…".into()
                } else if o.playlist {
                    format!(
                        "Item {} of {}",
                        done_items + 1,
                        j.items_total.max(done_items as u32 + 1)
                    )
                } else {
                    "Downloading".into()
                };
            });
        } else if let Some(t) = line.strip_prefix("OMNITITLE|") {
            if !o.playlist && !o.quiet_title {
                let t = t.to_string();
                update(app, &job.id, |j| {
                    if j.title == j.url || j.title.is_empty() {
                        j.title = t;
                    }
                });
            }
        } else if let Some(f) = line.strip_prefix("OMNIFILE|") {
            files.push(f.trim().to_string());
            let n = files.len() as u32;
            update(app, &job.id, |j| j.files = n);
        }
    })
    .await?;

    if files.is_empty() && ok {
        files = recent_files(&base_dir, started);
    }
    if files.is_empty() {
        return Err(if ok {
            if job.tool == "subtitles" {
                "This video has no subtitles".into()
            } else {
                "Nothing was downloaded".into()
            }
        } else {
            friendly_error(&err)
        });
    }
    let path = if files.len() == 1 {
        files[0].clone()
    } else {
        Path::new(&files[0])
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    let note = if !ok && o.playlist {
        format!("{} saved · some items were unavailable", files.len())
    } else {
        String::new()
    };
    Ok(Outcome {
        path,
        files: files.len() as u32,
        note,
    })
}

// ───────────────────────────── gallery-dl ─────────────────────────────

async fn run_gallery(
    app: &AppHandle,
    job: &Job,
    s: &Settings,
    dir: &Path,
) -> Result<Outcome, String> {
    if tools::find("gallery-dl").is_none() {
        return Err("gallery-dl is not installed".into());
    }
    let mut c = tools::cmd("gallery-dl");
    if s.organize {
        c.arg("-d").arg(dir);
    } else {
        c.arg("-D").arg(dir);
    }
    c.args(cookie_args(s));
    if !job.playlist && !gallery_first(&job.url) {
        c.args(["--range", "1-200"]);
    }
    c.arg("--").arg(&job.url);

    update(app, &job.id, |j| {
        j.engine = "gallery-dl".into();
        j.message = "Collecting media…".into();
    });

    let mut files: Vec<String> = Vec::new();
    let mut skipped = 0u32;
    let total = job.items_total;
    let (ok, err) = run_proc(app, &job.id, c, |line| {
        let (path, was_skip) = match line.strip_prefix("# ") {
            Some(p) => (p.trim(), true),
            None => (line, false),
        };
        if !(path.contains(":\\") || path.starts_with("\\\\")) {
            return;
        }
        files.push(path.to_string());
        if was_skip {
            skipped += 1;
        }
        let n = files.len() as u32;
        let pct = if total > 0 {
            (n as f64 / total as f64 * 100.0).min(99.0)
        } else {
            (100.0 * (1.0 - 0.9f64.powi(n as i32))).min(95.0)
        };
        update(app, &job.id, |j| {
            j.files = n;
            j.progress = j.progress.max(pct);
            j.speed = format!("{n} file{}", if n == 1 { "" } else { "s" });
            j.message = if was_skip {
                "Already saved, skipping".into()
            } else {
                "Saving media".into()
            };
        });
    })
    .await?;

    if files.is_empty() {
        return Err(if ok {
            "No media found at this link".into()
        } else {
            friendly_error(&err)
        });
    }
    let path = if files.len() == 1 {
        files[0].clone()
    } else {
        Path::new(&files[files.len() - 1])
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    let n = files.len() as u32;
    let note = if skipped == n {
        "Already in your library".into()
    } else if skipped > 0 {
        format!("{} new · {} already saved", n - skipped, skipped)
    } else {
        String::new()
    };
    Ok(Outcome {
        path,
        files: n,
        note,
    })
}

// ───────────────────────────── page media fallback ─────────────────────────────

fn meta_content(html: &str, keys: &[&str]) -> Option<String> {
    let lower = html.to_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("<meta") {
        let start = from + i;
        let end = lower[start..]
            .find('>')
            .map(|e| start + e)
            .unwrap_or(lower.len());
        let tag = &html[start..end];
        let tl = &lower[start..end];
        if keys
            .iter()
            .any(|k| tl.contains(&format!("\"{k}\"")) || tl.contains(&format!("'{k}'")))
            && let Some(ci) = tl.find("content=")
        {
            let rest = &tag[ci + 8..];
            let q = rest.chars().next().unwrap_or('"');
            if (q == '"' || q == '\'')
                && let Some(close) = rest[1..].find(q)
            {
                let v = rest[1..1 + close].replace("&amp;", "&");
                if v.starts_with("http") {
                    return Some(v);
                }
            }
        }
        from = end;
    }
    None
}

pub fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_end_matches('.').trim();
    let s: String = s.chars().take(150).collect();
    if s.is_empty() { "untitled".into() } else { s }
}

fn unique(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    (2..10_000)
        .map(|n| parent.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(path)
}

async fn run_page_media(
    app: &AppHandle,
    job: &Job,
    s: &Settings,
    dir: &Path,
) -> Result<Outcome, String> {
    update(app, &job.id, |j| {
        j.engine = "page".into();
        j.message = "Looking for media on the page…".into();
    });
    let out = tools::cmd("curl")
        .args(["-sL", "--max-time", "30", "-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36", &job.url])
        .output()
        .await
        .map_err(|e| e.to_string())?;
    let html = String::from_utf8_lossy(&out.stdout).to_string();
    let media = meta_content(
        &html,
        &[
            "og:video:secure_url",
            "og:video:url",
            "og:video",
            "twitter:player:stream",
        ],
    )
    .or_else(|| {
        if job.kind == "audio" {
            None
        } else {
            meta_content(&html, &["og:image:secure_url", "og:image", "twitter:image"])
        }
    })
    .ok_or("No downloadable media found on this page")?;

    let title = meta_content_text(&html).unwrap_or_else(|| site_of(&job.url));
    let ext = media
        .split(['?', '#'])
        .next()
        .and_then(|p| p.rsplit('.').next())
        .filter(|e| e.len() <= 4 && e.chars().all(char::is_alphanumeric))
        .unwrap_or("bin")
        .to_lowercase();
    let folder = if s.organize {
        dir.join(sanitize(&site_of(&job.url)))
    } else {
        dir.to_path_buf()
    };
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let target = unique(folder.join(format!("{}.{}", sanitize(&title), ext)));

    let mut c = tools::cmd("curl");
    c.args([
        "-sL",
        "--fail",
        "--max-time",
        "1800",
        "-A",
        "Mozilla/5.0",
        "-e",
        &job.url,
        "-o",
    ])
    .arg(&target)
    .arg(&media);
    let (ok, err) = run_proc(app, &job.id, c, |_| {}).await?;
    if !ok || !target.is_file() {
        let _ = std::fs::remove_file(&target);
        return Err(if err.trim().is_empty() {
            "Download failed".into()
        } else {
            err
        });
    }
    Ok(Outcome {
        path: target.to_string_lossy().to_string(),
        files: 1,
        note: String::new(),
    })
}

fn meta_content_text(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let i = lower.find("<title")?;
    let start = lower[i..].find('>')? + i + 1;
    let end = lower[start..].find("</title>")? + start;
    let t = html[start..end].trim().replace("&amp;", "&");
    if t.is_empty() { None } else { Some(t) }
}

// ───────────────────────────── Spotify ─────────────────────────────

fn tmpl_escape(s: &str) -> String {
    s.replace('%', "%%")
}

/// Literal value for `--parse-metadata VALUE:%(field)s` (colons must be escaped).
fn meta_literal(s: &str) -> String {
    tmpl_escape(s).replace(':', "\\:")
}

async fn run_spotify(
    app: &AppHandle,
    job: &Job,
    s: &Settings,
    dir: &Path,
) -> Result<Outcome, String> {
    update(app, &job.id, |j| {
        j.engine = "spotify".into();
        j.message = "Reading Spotify…".into();
    });
    let col = spotify::fetch(&job.url).await?;
    let n = col.tracks.len();
    let folder = match (col.kind.as_str(), s.organize) {
        ("track", true) => dir.join("Spotify"),
        ("track", false) => dir.to_path_buf(),
        (_, true) => dir.join("Spotify").join(sanitize(&col.name)),
        (_, false) => dir.join(sanitize(&col.name)),
    };
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    update(app, &job.id, |j| {
        j.items_total = n as u32;
        if j.title == j.url {
            j.title = if col.kind == "track" {
                format!("{} — {}", col.tracks[0].artists, col.name)
            } else {
                col.name.clone()
            };
        }
        if j.thumbnail.is_empty() {
            j.thumbnail = col.cover.clone();
        }
    });

    let mut saved: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for (i, t) in col.tracks.iter().enumerate() {
        if is_canceled(app, &job.id) {
            break;
        }
        let label = format!("{} — {}", t.artists, t.title);
        update(app, &job.id, |j| {
            j.message = format!("Matching {}/{}: {}", i + 1, n, label);
            j.speed.clear();
            j.eta.clear();
        });
        let name = sanitize(&format!("{} - {}", t.artists, t.title));
        let Some(vid) = spotify::find_on_youtube(t).await else {
            missing.push(label);
            continue;
        };
        let mut extra = vec![
            "--parse-metadata".to_string(),
            format!("{}:%(meta_title)s", meta_literal(&t.title)),
            "--parse-metadata".to_string(),
            format!("{}:%(meta_artist)s", meta_literal(&t.artists)),
        ];
        if col.kind == "album" {
            extra.push("--parse-metadata".into());
            extra.push(format!("{}:%(meta_album)s", meta_literal(&col.name)));
            extra.push("--parse-metadata".into());
            extra.push(format!("{}:%(meta_track)s", i + 1));
        }
        let opts = YtOpts {
            url: format!("https://www.youtube.com/watch?v={vid}"),
            audio: true,
            quality: "best".into(),
            playlist: false,
            out: format!("{}.%(ext)s", tmpl_escape(&name)),
            sub_dir: Some(folder.clone()),
            extra,
            base: i as f64 / n as f64 * 100.0,
            span: 100.0 / n as f64,
            quiet_title: true,
        };
        let mut sub = job.clone();
        sub.items_total = 1;
        match run_ytdlp(app, &sub, s, dir, &opts).await {
            Ok(o) => {
                saved.push(o.path);
                let k = saved.len() as u32;
                update(app, &job.id, |j| j.files = k);
            }
            Err(_) => missing.push(label),
        }
    }
    if saved.is_empty() {
        return Err(if missing.is_empty() {
            "Canceled".into()
        } else {
            "Could not find matching audio for these tracks".into()
        });
    }
    let path = if n == 1 {
        saved[0].clone()
    } else {
        folder.to_string_lossy().to_string()
    };
    let note = if missing.is_empty() {
        if n == 1 {
            String::new()
        } else {
            format!("{n} tracks saved")
        }
    } else {
        format!(
            "{} of {} tracks saved · {} not found",
            saved.len(),
            n,
            missing.len()
        )
    };
    Ok(Outcome {
        path,
        files: saved.len() as u32,
        note,
    })
}

/// Files written under `dir` since `since` (for tools that skip the media itself).
fn recent_files(dir: &Path, since: std::time::SystemTime) -> Vec<String> {
    fn walk(d: &Path, since: std::time::SystemTime, depth: u8, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth > 0 {
                    walk(&p, since, depth - 1, out);
                }
            } else if e
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t >= since)
                && !p.extension().is_some_and(|x| x == "part" || x == "ytdl")
            {
                out.push(p.to_string_lossy().to_string());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, since, 3, &mut out);
    out
}

// ───────────────────────────── local file tools (FFmpeg) ─────────────────────────────

async fn media_duration(path: &str) -> f64 {
    let out = tools::cmd("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=nw=1:nk=1",
            path,
        ])
        .output()
        .await;
    out.ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<f64>()
                .ok()
        })
        .unwrap_or(0.0)
}

async fn run_file_tool(app: &AppHandle, job: &Job) -> Result<Outcome, String> {
    let input = Path::new(&job.url);
    if !input.is_file() {
        return Err("The file was moved or deleted".into());
    }
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir = input.parent().map(Path::to_path_buf).unwrap_or_default();
    let dur = media_duration(&job.url).await;

    let mut c = tools::cmd("ffmpeg");
    c.args([
        "-hide_banner",
        "-nostats",
        "-y",
        "-progress",
        "pipe:1",
        "-i",
    ])
    .arg(&job.url);
    let target = match job.tool.as_str() {
        "to_mp3" => {
            c.args([
                "-vn",
                "-map_metadata",
                "0",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "0",
            ]);
            unique(dir.join(format!("{stem}.mp3")))
        }
        "to_mp4" => {
            c.args([
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "20",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-movflags",
                "+faststart",
            ]);
            unique(dir.join(format!("{stem} (mp4).mp4")))
        }
        _ => {
            // compress to fit a size limit (WhatsApp 16 MB, Discord 25 MB, …)
            if dur <= 0.0 {
                return Err("Could not read the video length".into());
            }
            let budget_kbit = job.target_mb.max(5) as f64 * 8.0 * 1024.0 * 0.93;
            let video_k = ((budget_kbit / dur) - 128.0).max(150.0) as u32;
            let height = if video_k < 700 {
                480
            } else if video_k < 2000 {
                720
            } else {
                1080
            };
            c.args([
                "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p",
            ])
            .arg("-b:v")
            .arg(format!("{video_k}k"))
            .arg("-maxrate")
            .arg(format!("{}k", video_k * 3 / 2))
            .arg("-bufsize")
            .arg(format!("{}k", video_k * 2))
            .arg("-vf")
            .arg(format!("scale=-2:'min({height},ih)'"))
            .args(["-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"]);
            unique(dir.join(format!("{stem} ({} MB).mp4", job.target_mb)))
        }
    };
    c.arg(&target);
    update(app, &job.id, |j| {
        j.engine = "ffmpeg".into();
        j.message = "Converting…".into();
    });
    let (ok, err) = run_proc(app, &job.id, c, |line| {
        if let Some(v) = line
            .strip_prefix("out_time_us=")
            .or_else(|| line.strip_prefix("out_time_ms="))
        {
            if let (Ok(us), true) = (v.trim().parse::<f64>(), dur > 0.0) {
                let pct = (us / 1_000_000.0 / dur * 100.0).clamp(0.0, 99.0);
                update(app, &job.id, |j| j.progress = j.progress.max(pct));
            }
        } else if let Some(sp) = line.strip_prefix("speed=") {
            let sp = sp.trim().to_string();
            update(app, &job.id, |j| j.speed = sp);
        }
    })
    .await?;
    if !ok || !target.is_file() {
        let _ = std::fs::remove_file(&target);
        return Err(err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Conversion failed")
            .to_string());
    }
    Ok(Outcome {
        path: target.to_string_lossy().to_string(),
        files: 1,
        note: String::new(),
    })
}
