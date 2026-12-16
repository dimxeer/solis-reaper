//! Site logins. Browsers on Windows lock their cookies, so instead the user
//! signs in once inside Solis Reaper. The session is exported to a
//! Netscape cookies.txt that yt-dlp and gallery-dl both read.

use serde::Serialize;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub struct Site {
    pub id: &'static str,
    pub name: &'static str,
    login: &'static str,
    domain: &'static str,
    session: &'static str,
}

pub const SITES: &[Site] = &[
    Site {
        id: "instagram",
        name: "Instagram",
        login: "https://www.instagram.com/accounts/login/",
        domain: "instagram.com",
        session: "sessionid",
    },
    Site {
        id: "facebook",
        name: "Facebook",
        login: "https://www.facebook.com/login/",
        domain: "facebook.com",
        session: "c_user",
    },
    Site {
        id: "x",
        name: "X (Twitter)",
        login: "https://x.com/i/flow/login",
        domain: "x.com",
        session: "auth_token",
    },
    Site {
        id: "tiktok",
        name: "TikTok",
        login: "https://www.tiktok.com/login",
        domain: "tiktok.com",
        session: "sessionid",
    },
    Site {
        id: "pinterest",
        name: "Pinterest",
        login: "https://www.pinterest.com/login/",
        domain: "pinterest.com",
        session: "_pinterest_sess",
    },
    Site {
        id: "reddit",
        name: "Reddit",
        login: "https://www.reddit.com/login/",
        domain: "reddit.com",
        session: "reddit_session",
    },
];

#[derive(Serialize, Clone)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub connected: bool,
}

pub fn cookie_file() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("com.dimxeer.solisreaper")
        .join("accounts.cookies.txt")
}

fn on_domain(cookie_domain: &str, site: &str) -> bool {
    let d = cookie_domain.trim_start_matches('.');
    d == site || d.ends_with(&format!(".{site}"))
}

fn all_cookies(app: &AppHandle) -> Vec<tauri::webview::Cookie<'static>> {
    app.get_webview_window("main")
        .and_then(|w| w.cookies().ok())
        .unwrap_or_default()
}

/// Write every supported site's cookies to the shared cookies.txt.
fn export(app: &AppHandle) -> Vec<Account> {
    let cookies = all_cookies(app);
    let mut lines = vec![
        "# Netscape HTTP Cookie File".to_string(),
        "# Written by Solis Reaper".to_string(),
    ];
    let far = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        + 365 * 86400) as i64;
    for c in &cookies {
        let Some(domain) = c.domain() else { continue };
        if !SITES.iter().any(|s| on_domain(domain, s.domain)) {
            continue;
        }
        let dom = if domain.starts_with('.') {
            domain.to_string()
        } else {
            format!(".{domain}")
        };
        let exp = c
            .expires_datetime()
            .map(|d| d.unix_timestamp())
            .unwrap_or(far);
        lines.push(format!(
            "{}\tTRUE\t{}\t{}\t{}\t{}\t{}",
            dom,
            c.path().unwrap_or("/"),
            if c.secure().unwrap_or(true) {
                "TRUE"
            } else {
                "FALSE"
            },
            exp,
            c.name(),
            c.value()
        ));
    }
    let _ = std::fs::write(cookie_file(), lines.join("\n") + "\n");
    status_from(&cookies)
}

fn status_from(cookies: &[tauri::webview::Cookie<'static>]) -> Vec<Account> {
    SITES
        .iter()
        .map(|s| Account {
            id: s.id.into(),
            name: s.name.into(),
            connected: cookies.iter().any(|c| {
                c.name() == s.session
                    && !c.value().is_empty()
                    && c.domain().is_some_and(|d| on_domain(d, s.domain))
            }),
        })
        .collect()
}

pub async fn status(app: AppHandle) -> Vec<Account> {
    // cookie reads must run off the main thread on Windows
    tauri::async_runtime::spawn_blocking(move || export(&app))
        .await
        .unwrap_or_default()
}

pub async fn connect(app: AppHandle, id: String) -> Result<(), String> {
    let site = SITES.iter().find(|s| s.id == id).ok_or("Unknown site")?;
    if let Some(old) = app.get_webview_window("login") {
        let _ = old.close();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let url = site.login.parse().map_err(|_| "bad url")?;
    let win = WebviewWindowBuilder::new(&app, "login", WebviewUrl::External(url))
        .title(format!("Sign in to {} · Solis Reaper", site.name))
        .inner_size(480.0, 760.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = win.set_focus();

    let session = site.session;
    let domain = site.domain;
    let name = site.name;
    tauri::async_runtime::spawn(async move {
        for _ in 0..600 {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let open = app.get_webview_window("login").is_some();
            let h = app.clone();
            let accounts = tauri::async_runtime::spawn_blocking(move || {
                let c = all_cookies(&h);
                let ok = c.iter().any(|x| {
                    x.name() == session
                        && !x.value().is_empty()
                        && x.domain().is_some_and(|d| on_domain(d, domain))
                });
                if ok { Some(export(&h)) } else { None }
            })
            .await
            .ok()
            .flatten();
            if let Some(acc) = accounts {
                // give the site a moment to set its remaining cookies
                tokio::time::sleep(Duration::from_millis(1500)).await;
                let h = app.clone();
                let acc = tauri::async_runtime::spawn_blocking(move || export(&h))
                    .await
                    .unwrap_or(acc);
                if let Some(w) = app.get_webview_window("login") {
                    let _ = w.close();
                }
                let _ = app.emit("accounts", &acc);
                let _ = app.emit("toast", format!("Connected to {name}"));
                return;
            }
            if !open {
                return;
            }
        }
    });
    Ok(())
}

pub async fn disconnect(app: AppHandle, id: String) -> Vec<Account> {
    let Some(site) = SITES.iter().find(|s| s.id == id) else {
        return vec![];
    };
    let domain = site.domain;
    let h = app.clone();
    let acc = tauri::async_runtime::spawn_blocking(move || {
        if let Some(w) = h.get_webview_window("main") {
            for c in all_cookies(&h) {
                if c.domain().is_some_and(|d| on_domain(d, domain)) {
                    let _ = w.delete_cookie(c);
                }
            }
        }
        export(&h)
    })
    .await
    .unwrap_or_default();
    let _ = app.emit("accounts", &acc);
    acc
}

/// Share / short links the engines don't understand: follow them first.
pub async fn resolve(url: &str) -> String {
    let u = url.to_lowercase();
    let short = [
        "instagram.com/share/",
        "facebook.com/share/",
        "fb.watch/",
        "vm.tiktok.com/",
        "vt.tiktok.com/",
        "tiktok.com/t/",
        "pin.it/",
        "t.co/",
        "on.soundcloud.com/",
        "spotify.link/",
    ]
    .iter()
    .any(|p| u.contains(p));
    if !short {
        return url.to_string();
    }
    let out = crate::tools::cmd("curl")
        .args([
            "-sL",
            "--max-time",
            "15",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            "-A",
            "Mozilla/5.0",
            url,
        ])
        .output()
        .await;
    let Ok(o) = out else { return url.to_string() };
    let target = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if !target.starts_with("http") || target.contains("/login") || target.contains("/accounts/") {
        return url.to_string();
    }
    // drop tracking parameters from Instagram / TikTok links
    if target.contains("instagram.com/") || target.contains("tiktok.com/") {
        return target.split('?').next().unwrap_or(&target).to_string();
    }
    target
}
