import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Kind = "video" | "audio" | "image";
export type Status = "queued" | "running" | "done" | "error" | "canceled";

export interface Entry {
  title: string;
  thumbnail: string;
}

export interface ProbeInfo {
  url: string;
  title: string;
  uploader: string;
  site: string;
  thumbnail: string;
  duration: number;
  kind: "video" | "audio" | "image" | "playlist" | "gallery";
  count: number;
  heights: number[];
  engine: string;
  entries: Entry[];
}

export interface Job {
  id: string;
  url: string;
  title: string;
  thumbnail: string;
  site: string;
  kind: Kind;
  quality: string;
  playlist: boolean;
  status: Status;
  progress: number;
  speed: string;
  eta: string;
  message: string;
  engine: string;
  output: string;
  files: number;
  items_total: number;
  error: string;
  created: number;
  tool: string;
}

export interface NewJob {
  url: string;
  kind: Kind;
  quality?: string;
  playlist: boolean;
  title?: string;
  thumbnail?: string;
  count?: number;
  tool?: string;
  start?: string;
  end?: string;
  target_mb?: number;
}

export interface HistoryItem {
  id: string;
  title: string;
  url: string;
  path: string;
  kind: string;
  site: string;
  thumbnail: string;
  files: number;
  finished_at: number;
}

export interface Settings {
  save_dir: string;
  organize: boolean;
  concurrency: number;
  video_quality: string;
  video_container: string;
  compat_h264: boolean;
  audio_format: string;
  cookies_browser: string;
  cookie_file: string;
  embed_subs: boolean;
  turbo: boolean;
  close_to_tray: boolean;
  notify: boolean;
  watch_clipboard: boolean;
}

export interface EngineInfo {
  name: string;
  found: boolean;
  path: string;
  version: string;
}

export interface SetupEvent {
  name: string;
  status: "downloading" | "done" | "error" | "finished";
  message: string;
}

export const api = {
  engines: () => invoke<EngineInfo[]>("engines"),
  installEngines: () => invoke<string[]>("install_engines"),
  setupBusy: () => invoke<boolean>("setup_busy"),
  updateEngines: () => invoke<string>("update_engines"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  probe: (url: string) => invoke<ProbeInfo>("probe", { url }),
  enqueue: (jobs: NewJob[]) => invoke<Job[]>("enqueue", { jobs }),
  listJobs: () => invoke<Job[]>("list_jobs"),
  cancel: (id: string) => invoke<void>("cancel_job", { id }),
  retry: (id: string) => invoke<void>("retry_job", { id }),
  remove: (id: string) => invoke<void>("remove_job", { id }),
  clearFinished: () => invoke<void>("clear_finished"),
  history: () => invoke<HistoryItem[]>("get_history"),
  removeHistory: (id: string | null) => invoke<void>("remove_history", { id }),
  reveal: (path: string) => invoke<void>("reveal", { path }),
  openFile: (path: string) => invoke<void>("open_file", { path }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  pickFile: () => invoke<string | null>("pick_file"),
  clipboard: () => invoke<string>("read_clipboard"),
  accounts: () => invoke<{ id: string; name: string; connected: boolean }[]>("accounts_status"),
  connect: (id: string) => invoke<void>("connect_account", { id }),
  disconnect: (id: string) => invoke<{ id: string; name: string; connected: boolean }[]>("disconnect_account", { id }),
  pickMedia: () => invoke<string | null>("pick_media"),
  checkUpdate: (notify: boolean) =>
    invoke<{ version: string; current: string; notes: string; page: string; installer: string } | null>("check_update", { notify }),
  installUpdate: (url: string) => invoke<void>("install_update", { url }),
  version: () => invoke<string>("app_version"),
  setMini: (on: boolean) => invoke<void>("set_mini", { on }),
  win: (action: "minimize" | "maximize" | "close" | "quit") => invoke<void>("win_action", { action }),
};

export function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => cb(e.payload));
}

/** Pull every http(s) link out of arbitrary pasted text. */
export function extractUrls(text: string): string[] {
  const found = text.match(/https?:\/\/[^\s"'<>]+/gi) ?? [];
  return [...new Set(found.map((u) => u.replace(/[),.;]+$/, "")))];
}

export function fmtDuration(sec: number): string {
  if (!sec || sec <= 0) return "";
  const s = Math.round(sec);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  return h ? `${h}:${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}` : `${m}:${String(r).padStart(2, "0")}`;
}

export function fmtAgo(unix: number): string {
  const d = Date.now() / 1000 - unix;
  if (d < 60) return "just now";
  if (d < 3600) return `${Math.floor(d / 60)} min ago`;
  if (d < 86400) return `${Math.floor(d / 3600)} h ago`;
  if (d < 86400 * 7) return `${Math.floor(d / 86400)} d ago`;
  return new Date(unix * 1000).toLocaleDateString();
}
