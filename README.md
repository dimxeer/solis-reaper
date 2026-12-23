<div align="center">

<img src="static/logo.svg" width="112" alt="Solis Reaper logo" />

# Solis Reaper

**Paste a link. Get the file.**
A free, open-source downloader for videos, music and images from 1,800+ sites, built for Windows.

[![Latest release](https://img.shields.io/github/v/release/dimxeer/solis-reaper?color=ff3b7a&label=download)](https://github.com/dimxeer/solis-reaper/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/dimxeer/solis-reaper/total?color=ff3b7a)](https://github.com/dimxeer/solis-reaper/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-ff3b7a)](LICENSE)
[![Stars](https://img.shields.io/github/stars/dimxeer/solis-reaper?style=social)](https://github.com/dimxeer/solis-reaper/stargazers)

<img src="docs/home.webp" width="860" alt="Solis Reaper home page with a video ready to download" />

</div>

<table>
  <tr>
    <td><img src="docs/tools.webp" alt="Tools: MP3, clip, thumbnail, subtitles, shrink, convert" /></td>
    <td><img src="docs/downloads.webp" alt="Downloads running side by side" /></td>
    <td><img src="docs/library.webp" alt="Library of finished downloads" /></td>
  </tr>
  <tr>
    <td align="center"><b>Tools</b></td>
    <td align="center"><b>Downloads</b></td>
    <td align="center"><b>Library</b></td>
  </tr>
</table>

<sub>Screenshots use demo data: [Blender open movies](https://studio.blender.org/films/), CC BY.</sub>

### See it work

<a href="docs/demo.mp4"><img src="docs/demo.webp" width="860" alt="Screen recording: copy a link, pick a quality, download" /></a>

<sub>Sped up 1.5×. Click for the sharper video.</sub>

## Why Solis Reaper

Most downloaders are full of ads, ask you to install things, or open a black terminal window. Solis Reaper is one small app (about 6 MB) that sets itself up on first launch and stays out of your way.

- **Any site.** YouTube, Instagram, TikTok, Facebook, X, Pinterest, Reddit, SoundCloud, Vimeo, Twitch and [1,800+ more](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md).
- **Spotify to MP3.** Tracks, albums and playlists are matched to the same song by artist, title and exact length, then tagged with the right title, artist and cover.
- **Whole profiles and playlists.** Every file gets a unique name, sorted into `Site\Creator\` folders. Nothing is ever overwritten.
- **Photos too.** Instagram posts and carousels, Pinterest boards and galleries are saved in original quality.
- **Batch.** Paste ten links at once. Up to six download in parallel, the rest wait in a queue.
- **Plays everywhere.** Videos are saved as H.264 MP4 by default, so they open in Windows, Premiere, phones and WhatsApp.
- **Stays out of the way.** Close it and it keeps working from the tray. A mini window sits on top while you browse.
- **Copy, come back, download.** Copy a link anywhere and Solis Reaper offers it the moment you return.
- **Private content.** Use your browser's login (Firefox, Chrome, Edge, Brave…) or a `cookies.txt` for content that needs sign-in.

## Install

1. Download the file ending in **`x64-setup.exe`** from the [latest release](https://github.com/dimxeer/solis-reaper/releases/latest).
2. Run it. No admin rights needed.
3. On first launch the app downloads its engines (yt-dlp, FFmpeg, gallery-dl, Deno) from their official releases (about 300 MB, once). That's it.

> **Seeing "Windows protected your PC"?** Click **More info**, then **Run anyway**. Windows shows this because the installer isn't code-signed yet. Only download it from this repo's releases page; the full source and the [build workflow](.github/workflows/release.yml) are public.

> Windows 10 or 11 (64-bit). macOS and Linux builds are on the roadmap: help wanted!

## Keyboard

| Keys | Action |
| --- | --- |
| `Ctrl` `V` anywhere | Paste a link and analyze it |
| `Enter` | Analyze |
| `Ctrl` `Enter` | Download right away |
| `Ctrl` `1`–`5` | Switch page |
| `Esc` | Clear |

## Build from source

You need [Node.js 20+](https://nodejs.org) and [Rust](https://rustup.rs).

```powershell
git clone https://github.com/dimxeer/solis-reaper
cd solis-reaper
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # make the installer in src-tauri/target/release/bundle
```

### How it works

```
Svelte 5 UI  ──invoke/events──▶  Rust core (Tauri 2)
                                   ├─ jobs.rs     queue, routing, progress, file naming
                                   ├─ probe.rs    link analysis
                                   ├─ spotify.rs  Spotify → YouTube matching
                                   ├─ setup.rs    first-run engine download
                                   └─ store.rs    settings + library (JSON)
                                        │
                     yt-dlp · gallery-dl · FFmpeg · Deno (hidden child processes)
```

Every link goes to the engine that fits it best: gallery-dl first for photo sites, yt-dlp first for video sites, each falling back to the other, and finally to the media embedded in the page itself.

## Contributing

Solis Reaper gets better every time someone fixes a site, polishes a screen or translates a word. Start with **[CONTRIBUTING.md](CONTRIBUTING.md)**, then pick an issue labelled [`good first issue`](https://github.com/dimxeer/solis-reaper/labels/good%20first%20issue).

**Roadmap:** macOS and Linux builds · translations (Sinhala, Tamil, Hindi…) · scheduled downloads · speed limit · built-in player · browser extension · auto-update.

## Legal

Solis Reaper is a tool. Download only content you own or have permission to save, and respect each site's terms and your local copyright laws. The authors are not responsible for how it is used. Solis Reaper is not affiliated with YouTube, Spotify, Instagram or any other site.

## Credits

Built on the shoulders of [yt-dlp](https://github.com/yt-dlp/yt-dlp), [gallery-dl](https://codeberg.org/mikf/gallery-dl), [FFmpeg](https://ffmpeg.org), [Deno](https://deno.com) and [Tauri](https://tauri.app).

<div align="center">

Created by **[dimxeer](https://github.com/dimxeer)** · MIT License

If Solis Reaper saved you time, give it a ⭐ so more people can find it.

</div>
