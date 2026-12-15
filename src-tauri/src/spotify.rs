//! Spotify support: read the public embed page for track metadata, then find
//! the matching audio on YouTube by artist + title + exact duration.

use crate::tools;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Track {
    pub title: String,
    pub artists: String,
    pub duration_s: f64,
}

#[derive(Debug, Clone)]
pub struct Collection {
    pub kind: String, // track | album | playlist
    pub name: String,
    pub cover: String,
    pub tracks: Vec<Track>,
}

pub fn is_spotify(url: &str) -> bool {
    let u = url.to_lowercase();
    u.contains("open.spotify.com/") || u.contains("spotify.link/")
}

async fn curl(args: &[&str]) -> Result<String, String> {
    let out = tools::cmd("curl")
        .args(["-sL", "--max-time", "25", "-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36"])
        .args(args)
        .output()
        .await
        .map_err(|e| format!("curl failed: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// (kind, id) from any open.spotify.com URL, following spotify.link short links.
async fn parse_url(url: &str) -> Result<(String, String), String> {
    let mut u = url.to_string();
    if u.contains("spotify.link/") {
        u = curl(&["-o", "NUL", "-w", "%{url_effective}", url]).await?;
    }
    let path = u
        .split("open.spotify.com/")
        .nth(1)
        .ok_or("Not a Spotify link")?;
    let segs: Vec<&str> = path
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .split('/')
        .filter(|s| !s.is_empty() && !s.starts_with("intl-"))
        .collect();
    for w in segs.windows(2) {
        if ["track", "album", "playlist"].contains(&w[0]) {
            return Ok((w[0].to_string(), w[1].to_string()));
        }
    }
    Err("Only Spotify tracks, albums and playlists are supported".into())
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or("")
        .replace('\u{a0}', " ")
        .trim()
        .to_string()
}

pub async fn fetch(url: &str) -> Result<Collection, String> {
    let (kind, id) = parse_url(url).await?;
    let html = curl(&[&format!("https://open.spotify.com/embed/{kind}/{id}")]).await?;
    let start = html
        .find("id=\"__NEXT_DATA__\"")
        .and_then(|i| html[i..].find('>').map(|j| i + j + 1))
        .ok_or("Spotify page could not be read (try again later)")?;
    let end = html[start..]
        .find("</script>")
        .ok_or("Spotify page format changed")?
        + start;
    let data: Value = serde_json::from_str(&html[start..end]).map_err(|e| e.to_string())?;
    let e = data
        .pointer("/props/pageProps/state/data/entity")
        .ok_or("Spotify item not found (private or region-locked?)")?;

    let cover = e
        .pointer("/coverArt/sources/0/url")
        .or_else(|| e.pointer("/visualIdentity/image/0/url"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let mut tracks = Vec::new();
    if kind == "track" {
        let artists = e
            .get("artists")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| s(x, "name"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        tracks.push(Track {
            title: s(e, "name"),
            artists,
            duration_s: e.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0,
        });
    } else if let Some(list) = e.get("trackList").and_then(Value::as_array) {
        for t in list {
            tracks.push(Track {
                title: s(t, "title"),
                artists: s(t, "subtitle"),
                duration_s: t.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0,
            });
        }
    }
    if tracks.is_empty() {
        return Err("No tracks found in this Spotify link".into());
    }
    let name = if kind == "track" {
        tracks[0].title.clone()
    } else {
        s(e, "name")
    };
    Ok(Collection {
        kind,
        name,
        cover,
        tracks,
    })
}

fn norm(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const BAD: &[&str] = &[
    "karaoke",
    "instrumental",
    "cover",
    "remix",
    "live",
    "sped up",
    "slowed",
    "reverb",
    "8d",
    "nightcore",
    "1 hour",
    "extended",
    "tutorial",
    "reaction",
    "lyrics translation",
];

/// Best YouTube video id for a Spotify track, or None.
pub async fn find_on_youtube(t: &Track) -> Option<String> {
    let first_artist = t.artists.split(',').next().unwrap_or("").trim().to_string();
    let query = format!("ytsearch10:{} - {} audio", first_artist, t.title);
    let out = tools::cmd("yt-dlp")
        .args(["--flat-playlist", "-J", "--no-warnings", &query])
        .output()
        .await
        .ok()?;
    let v: Value = serde_json::from_slice(&out.stdout).ok()?;
    let entries = v.get("entries")?.as_array()?;

    let want_title = norm(&t.title);
    let want_artist = norm(&first_artist);
    let src_lower = t.title.to_lowercase();

    let mut best: Option<(f64, String)> = None;
    for (rank, en) in entries.iter().enumerate() {
        let id = s(en, "id");
        if id.is_empty() {
            continue;
        }
        let title = s(en, "title");
        let lt = title.to_lowercase();
        let channel = norm(&format!("{} {}", s(en, "channel"), s(en, "uploader")));
        let dur = en.get("duration").and_then(Value::as_f64).unwrap_or(0.0);

        let mut score = 0.0;
        if t.duration_s > 0.0 && dur > 0.0 {
            let diff = (dur - t.duration_s).abs();
            score += if diff <= 2.5 {
                40.0
            } else if diff <= 6.0 {
                25.0
            } else if diff <= 15.0 {
                5.0
            } else {
                -40.0
            };
        }
        if norm(&title).contains(&want_title) {
            score += 25.0;
        }
        if !want_artist.is_empty()
            && (channel.contains(&want_artist) || norm(&title).contains(&want_artist))
        {
            score += 20.0;
        }
        if channel.ends_with(" topic") {
            score += 10.0;
        }
        if lt.contains("official audio") {
            score += 6.0;
        }
        for b in BAD {
            if lt.contains(b) && !src_lower.contains(b) {
                score -= 35.0;
            }
        }
        score -= rank as f64 * 1.5;
        if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
            best = Some((score, id));
        }
    }
    best.filter(|(sc, _)| *sc > 10.0).map(|(_, id)| id)
}
