//! Link analysis: what is behind a URL, before downloading it.

use crate::store::Settings;
use crate::{spotify, tools};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Entry {
    pub title: String,
    pub thumbnail: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ProbeInfo {
    pub url: String,
    pub title: String,
    pub uploader: String,
    pub site: String,
    pub thumbnail: String,
    pub duration: f64,
    /// video | audio | image | playlist | gallery
    pub kind: String,
    pub count: u32,
    pub heights: Vec<u32>,
    pub engine: String,
    pub entries: Vec<Entry>,
}

/// Sites whose posts are mostly pictures: gallery-dl handles them best.
pub fn gallery_first(url: &str) -> bool {
    let u = url.to_lowercase();
    [
        "instagram.com",
        "pinterest.",
        "pin.it/",
        "deviantart.com",
        "artstation.com",
        "imgur.com",
        "danbooru.",
        "gelbooru.",
        "unsplash.com",
        "behance.net",
        "flickr.com",
        "tumblr.com",
        "pixiv.net",
        "kemono.",
        "coomer.",
        "wallhaven.cc",
        "500px.com",
        "vsco.co",
        "bsky.app",
        "threads.net",
        "/photo/",
    ]
    .iter()
    .any(|d| u.contains(d))
}

pub fn site_of(url: &str) -> String {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches("www.")
        .trim_start_matches("m.");
    let parts: Vec<&str> = host.split('.').collect();
    let name = if parts.len() >= 2 {
        parts[parts.len() - 2]
    } else {
        host
    };
    brand(name)
}

/// The way a site writes its own name. Short-link hosts map to the real site.
fn brand(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "" => return "Web".into(),
        "youtube" | "youtu" | "youtubetab" => "YouTube",
        "tiktok" => "TikTok",
        "pin" => "Pinterest",
        "fb" => "Facebook",
        "instagr" => "Instagram",
        "redd" => "Reddit",
        "soundcloud" => "SoundCloud",
        _ => {
            let mut c = name.chars();
            let first: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
            return first + c.as_str();
        }
    }
    .into()
}

pub fn cookie_args(s: &Settings) -> Vec<String> {
    if !s.cookie_file.trim().is_empty() && std::path::Path::new(s.cookie_file.trim()).is_file() {
        return vec!["--cookies".into(), s.cookie_file.trim().into()];
    }
    let own = crate::accounts::cookie_file();
    if std::fs::metadata(&own)
        .map(|m| m.len() > 80)
        .unwrap_or(false)
    {
        return vec!["--cookies".into(), own.to_string_lossy().to_string()];
    }
    if !s.cookies_browser.is_empty() && s.cookies_browser != "none" {
        return vec!["--cookies-from-browser".into(), s.cookies_browser.clone()];
    }
    vec![]
}

fn st(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(x) = v.get(*k).and_then(Value::as_str)
            && !x.trim().is_empty()
        {
            return x.trim().to_string();
        }
    }
    String::new()
}

fn thumb(v: &Value) -> String {
    let t = st(v, &["thumbnail"]);
    if !t.is_empty() {
        return t;
    }
    v.get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|a| {
            // YouTube album covers need a signed link (?sqp=…). yt-dlp also lists a
            // guessed unsigned one, which only returns a gray placeholder.
            a.iter()
                .rev()
                .map(|x| st(x, &["url"]))
                .find(|u| !u.contains("ytimg.com/s_p/") || u.contains('?'))
        })
        .unwrap_or_default()
}

async fn run_json(mut c: tokio::process::Command, secs: u64) -> Result<(Vec<u8>, String), String> {
    let out = tokio::time::timeout(Duration::from_secs(secs), c.output())
        .await
        .map_err(|_| "Timed out while reading the link".to_string())?
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                "A download engine is missing. Press Try again at the top of the window.".into()
            }
            _ => e.to_string(),
        })?;
    Ok((out.stdout, String::from_utf8_lossy(&out.stderr).to_string()))
}

pub fn friendly_error(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .find(|l| l.contains("ERROR") || l.contains("[error]"))
        .unwrap_or_else(|| stderr.lines().last().unwrap_or("Unknown error"));
    let l = line.to_lowercase();
    if l.contains("login")
        || l.contains("cookies")
        || l.contains("sign in")
        || l.contains("private")
        || l.contains("401")
        || l.contains("unauthorized")
        || l.contains("empty media response")
    {
        return "This needs you to be signed in. Open Settings → Accounts, connect the site once, then retry.".into();
    }
    if l.contains("unsupported url") {
        return "This site is not supported.".into();
    }
    if l.contains("429") || l.contains("rate") {
        return "The site is rate-limiting requests. Wait a few minutes and retry.".into();
    }
    if l.contains("geo") || l.contains("not available in your country") {
        return "This content is blocked in your region.".into();
    }
    if l.contains("could not copy") && l.contains("cookie") {
        return "Close the browser so its cookies can be read, or use a cookies.txt file.".into();
    }
    line.split("ERROR:")
        .last()
        .unwrap_or(line)
        .trim()
        .chars()
        .take(220)
        .collect()
}

async fn probe_ytdlp(url: &str, s: &Settings) -> Result<ProbeInfo, String> {
    crate::setup::wait_for("yt-dlp").await;
    let mut c = tools::cmd("yt-dlp");
    c.args([
        "-J",
        "--flat-playlist",
        "--playlist-end",
        "60",
        "--no-warnings",
    ])
    .args(cookie_args(s))
    .arg(url);
    let (out, err) = run_json(c, 60).await?;
    let v: Value = serde_json::from_slice(&out).map_err(|_| friendly_error(&err))?;
    if !v.is_object() || (st(&v, &["title", "id"]).is_empty() && v.get("entries").is_none()) {
        return Err(friendly_error(&err));
    }

    let mut info = ProbeInfo {
        url: url.into(),
        title: better_title(
            st(&v, &["title", "fulltitle", "id"]),
            &st(&v, &["description"]),
        ),
        uploader: st(
            &v,
            &[
                "uploader",
                "channel",
                "creator",
                "uploader_id",
                "playlist_uploader",
            ],
        ),
        site: brand(&st(&v, &["extractor_key", "webpage_url_domain"])),
        thumbnail: thumb(&v),
        duration: v.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
        engine: "yt-dlp".into(),
        count: 1,
        ..Default::default()
    };
    if info.site == "Web" {
        info.site = site_of(url);
    }

    if let Some(entries) = v.get("entries").and_then(Value::as_array) {
        info.kind = "playlist".into();
        info.count = v
            .get("playlist_count")
            .and_then(Value::as_u64)
            .map(|n| n as u32)
            .unwrap_or(entries.len() as u32);
        info.entries = entries
            .iter()
            .take(12)
            .map(|e| Entry {
                title: st(e, &["title", "id"]),
                thumbnail: thumb(e),
            })
            .collect();
        if info.thumbnail.is_empty() {
            info.thumbnail = info
                .entries
                .iter()
                .find(|e| !e.thumbnail.is_empty())
                .map(|e| e.thumbnail.clone())
                .unwrap_or_default();
        }
        return Ok(info);
    }

    let mut heights: Vec<u32> = v
        .get("formats")
        .and_then(Value::as_array)
        .map(|fs| {
            fs.iter()
                .filter(|f| st(f, &["vcodec"]) != "none")
                .filter_map(|f| f.get("height").and_then(Value::as_u64).map(|h| h as u32))
                .filter(|h| *h >= 144)
                .collect()
        })
        .unwrap_or_default();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    let ext = st(&v, &["ext"]).to_lowercase();
    info.kind = if ["jpg", "jpeg", "png", "webp", "gif"].contains(&ext.as_str()) {
        "image".into()
    } else if heights.is_empty() && st(&v, &["vcodec"]) == "none" {
        "audio".into()
    } else {
        "video".into()
    };
    info.heights = heights;
    Ok(info)
}

async fn probe_gallery(url: &str, s: &Settings) -> Result<ProbeInfo, String> {
    crate::setup::wait_for("gallery-dl").await;
    let mut c = tools::cmd("gallery-dl");
    c.args(["-j", "--range", "1-40"])
        .args(cookie_args(s))
        .arg(url);
    let (out, err) = run_json(c, 60).await?;
    let v: Value = serde_json::from_slice(&out).map_err(|_| friendly_error(&err))?;
    let arr = v.as_array().ok_or("No media found")?;

    let mut info = ProbeInfo {
        url: url.into(),
        engine: "gallery-dl".into(),
        site: site_of(url),
        ..Default::default()
    };
    let mut videos = 0;
    let mut gallery_err = String::new();
    for msg in arr {
        let Some(m) = msg.as_array() else { continue };
        let typ = m.first().and_then(Value::as_i64).unwrap_or(0);
        if typ == -1 {
            if let Some(msg) = m
                .get(1)
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
            {
                gallery_err = format!("ERROR: {msg}");
            }
            continue;
        }
        if typ == 3 {
            let media = m.get(1).and_then(Value::as_str).unwrap_or("").to_string();
            let kw = m.get(2).cloned().unwrap_or(Value::Null);
            let ext = st(&kw, &["extension"]).to_lowercase();
            let is_video = ["mp4", "webm", "mov", "m4v"].contains(&ext.as_str());
            if is_video {
                videos += 1;
            }
            if info.title.is_empty() {
                info.title = st(&kw, &["description", "title", "content", "caption"])
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(140)
                    .collect();
            }
            if info.uploader.is_empty() {
                info.uploader = st(
                    &kw,
                    &[
                        "username",
                        "fullname",
                        "owner_username",
                        "author_name",
                        "user",
                        "uploader",
                    ],
                );
                if info.uploader.is_empty()
                    && let Some(u) = kw
                        .get("user")
                        .or_else(|| kw.get("author"))
                        .or_else(|| kw.get("owner"))
                {
                    info.uploader = st(u, &["username", "name", "full_name"]);
                }
            }
            let preview = if is_video {
                st(&kw, &["display_url", "thumbnail", "preview_url"])
            } else {
                media.clone()
            };
            if info.thumbnail.is_empty() && preview.starts_with("http") {
                info.thumbnail = preview.clone();
            }
            if info.entries.len() < 12 {
                info.entries.push(Entry {
                    title: format!("{} · {}", st(&kw, &["filename", "id"]), ext),
                    thumbnail: if preview.starts_with("http") {
                        preview
                    } else {
                        String::new()
                    },
                });
            }
            info.count += 1;
        }
    }
    if info.count == 0 {
        let err = if gallery_err.is_empty() {
            err
        } else {
            gallery_err
        };
        return Err(if err.trim().is_empty() {
            "No media found at this link".into()
        } else {
            friendly_error(&err)
        });
    }
    if info.title.is_empty() {
        info.title = if info.uploader.is_empty() {
            format!("{} media", info.site)
        } else {
            format!("{} · {}", info.uploader, info.site)
        };
    }
    info.kind = if info.count > 1 {
        "gallery".into()
    } else if videos == 1 {
        "video".into()
    } else {
        "image".into()
    };
    Ok(info)
}

async fn probe_spotify(url: &str) -> Result<ProbeInfo, String> {
    let col = spotify::fetch(url).await?;
    let first = &col.tracks[0];
    Ok(ProbeInfo {
        url: url.into(),
        title: col.name.clone(),
        uploader: if col.kind == "track" {
            first.artists.clone()
        } else {
            format!("Spotify {}", col.kind)
        },
        site: "Spotify".into(),
        thumbnail: col.cover.clone(),
        duration: if col.kind == "track" {
            first.duration_s
        } else {
            0.0
        },
        kind: if col.kind == "track" {
            "audio".into()
        } else {
            "playlist".into()
        },
        count: col.tracks.len() as u32,
        heights: vec![],
        engine: "spotify".into(),
        entries: col
            .tracks
            .iter()
            .take(12)
            .map(|t| Entry {
                title: format!("{} — {}", t.artists, t.title),
                thumbnail: String::new(),
            })
            .collect(),
    })
}

pub async fn probe(url: &str, s: &Settings) -> Result<ProbeInfo, String> {
    if spotify::is_spotify(url) {
        return probe_spotify(url).await;
    }
    if gallery_first(url) {
        match probe_gallery(url, s).await {
            Ok(i) => return Ok(i),
            Err(e) => return probe_ytdlp(url, s).await.map_err(|_| e),
        }
    }
    match probe_ytdlp(url, s).await {
        Ok(i) => Ok(i),
        Err(e) => probe_gallery(url, s).await.map_err(|_| e),
    }
}

/// Instagram/Threads give "Video by user" as the title; the caption is the real name.
pub fn better_title(title: String, caption: &str) -> String {
    let generic = ["Video by ", "Photo by ", "Post by ", "Reel by "]
        .iter()
        .any(|p| title.starts_with(p));
    let line = caption
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if !generic || line.is_empty() {
        return title;
    }
    let mut t: String = line.chars().take(80).collect();
    if line.chars().count() > 80 {
        t = t.trim_end().to_string() + "…";
    }
    t
}
