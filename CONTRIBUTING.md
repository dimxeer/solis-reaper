# Contributing to Solis Reaper

Thanks for helping! Every contribution counts: bug reports, site fixes, design polish, docs and translations.

## Quick start

```powershell
git clone https://github.com/<you>/solis-reaper
cd solis-reaper
npm install
npm run tauri dev
```

You need Node.js 20+ and Rust (stable). The first `tauri dev` takes a few minutes to compile.

## Where things live

| Path | What |
| --- | --- |
| `src/routes/+page.svelte` | App shell: title bar, sidebar, toasts |
| `src/lib/views/` | Pages: Download, Queue, Library, Settings, Mini |
| `src/lib/api.ts` | Every call into Rust, with types |
| `src/app.css` | Design tokens (colours, spacing, type) and shared components |
| `src-tauri/src/jobs.rs` | Queue, engine routing, progress parsing, file naming |
| `src-tauri/src/probe.rs` | Link analysis and friendly error messages |
| `src-tauri/src/spotify.rs` | Spotify metadata and YouTube matching |
| `src-tauri/src/setup.rs` | First-run engine download |

## Rules of thumb

- **Use the design tokens** in `app.css`. No hard-coded colours or sizes in components.
- **Never block the UI.** Engines run as hidden child processes. Report progress through `jobs::update`.
- **Never overwrite user files.** Every name carries a unique ID or goes through `unique()`.
- **Plain words in the UI.** Errors say what happened and what to do next.
- Run `npm run check` and `cargo clippy` before you open a pull request.

## A site doesn't work?

Most site breakage is fixed upstream in [yt-dlp](https://github.com/yt-dlp/yt-dlp) or [gallery-dl](https://github.com/mikf/gallery-dl). Press **Settings → Engines → Update now** first. If it still fails, open a *Site broken* issue with the link and the error message.

## Pull requests

1. Fork, then create a branch: `git checkout -b fix/instagram-stories`.
2. Keep each PR to one change and describe what you tested.
3. Add a screenshot for UI changes.
4. By contributing, you agree your work is released under the MIT License.

Be kind: see the [Code of Conduct](CODE_OF_CONDUCT.md).
