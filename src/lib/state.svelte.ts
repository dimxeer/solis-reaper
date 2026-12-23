import { api, on, type SetupEvent, type EngineInfo, type HistoryItem, type Job, type Settings } from "./api";

export type View = "download" | "tools" | "queue" | "library" | "settings";
export type ToolId = "clip" | "thumbnail" | "subtitles" | "audio" | "to_mp3" | "to_mp4" | "compress";

export interface Account {
  id: string;
  name: string;
  connected: boolean;
}

interface Toast {
  id: number;
  text: string;
  tone: "ok" | "err" | "info";
}

export interface UpdateInfo {
  version: string;
  current: string;
  notes: string;
  page: string;
  installer: string;
}

export const app = $state({
  version: "",
  update: null as UpdateInfo | null,
  view: "download" as View,
  jobs: [] as Job[],
  history: [] as HistoryItem[],
  settings: null as Settings | null,
  engines: [] as EngineInfo[],
  toasts: [] as Toast[],
  setup: { busy: false, message: "", errors: [] as string[] },
  tool: null as null | { id: ToolId; url?: string; file?: string },
  accounts: [] as Account[],
});

let toastId = 0;
export function toast(text: string, tone: Toast["tone"] = "info") {
  const id = ++toastId;
  app.toasts.push({ id, text, tone });
  setTimeout(() => {
    app.toasts = app.toasts.filter((t) => t.id !== id);
  }, tone === "err" ? 6000 : 3200);
}

export function upsertJob(j: Job) {
  const i = app.jobs.findIndex((x) => x.id === j.id);
  if (i === -1) app.jobs.push(j);
  else app.jobs[i] = j;
}

export const active = () => app.jobs.filter((j) => j.status === "running" || j.status === "queued");

let started = false;
export async function init() {
  if (started) return;
  started = true;
  const [settings, jobs, history] = await Promise.all([api.getSettings(), api.listJobs(), api.history()]);
  app.settings = settings;
  app.jobs = jobs;
  app.history = history;
  api.version().then((v) => (app.version = v));
  // look for a new release now and every 6 hours; tell the OS once per version
  const look = async () => {
    const seen = localStorage.getItem("update-notified");
    const u = await api.checkUpdate(false).catch(() => null);
    if (u && seen !== u.version) {
      await api.checkUpdate(true).catch(() => null);
      localStorage.setItem("update-notified", u.version);
    }
    app.update = u;
  };
  setTimeout(look, 4000);
  setInterval(look, 6 * 60 * 60 * 1000);
  await on<Job>("job", upsertJob);
  await on<Job[]>("jobs", (list) => (app.jobs = list));
  await on<HistoryItem[]>("history", (h) => (app.history = h));
  await on<string>("toast", (t) => toast(t, "ok"));
  await on<Account[]>("accounts", (a) => (app.accounts = a));
  api.accounts().then((a) => (app.accounts = a));
  await on<SetupEvent>("setup", (e) => {
    if (e.status === "downloading") {
      app.setup.busy = true;
      app.setup.message = e.message;
      app.setup.errors = app.setup.errors.filter((x) => !x.startsWith(e.name));
    } else if (e.status === "error") {
      app.setup.errors.push(e.message);
    } else if (e.status === "finished") {
      // refresh the list first, or the "didn't finish" banner flashes on success
      api.engines().then((x) => {
        app.engines = x;
        app.setup.busy = false;
        app.setup.message = "";
        if (!app.setup.errors.length) toast("Ready. You can start downloading.", "ok");
      });
    }
  });
  app.setup.busy = await api.setupBusy();
  if (app.setup.busy) app.setup.message = "Setting up download engines…";
  api.engines().then((e) => (app.engines = e));
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
export function saveSettings() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    if (app.settings) app.settings = await api.saveSettings($state.snapshot(app.settings) as Settings);
  }, 250);
}

export async function guard<T>(p: Promise<T>): Promise<T | undefined> {
  try {
    return await p;
  } catch (e) {
    toast(String(e), "err");
    return undefined;
  }
}

/** Which account a link needs, by host. */
export function siteFor(url: string): string | null {
  const u = url.toLowerCase();
  if (u.includes("instagram.com")) return "instagram";
  if (u.includes("facebook.com") || u.includes("fb.watch")) return "facebook";
  if (u.includes("x.com/") || u.includes("twitter.com") || u.includes("t.co/")) return "x";
  if (u.includes("tiktok.com")) return "tiktok";
  if (u.includes("pinterest.") || u.includes("pin.it")) return "pinterest";
  if (u.includes("reddit.com") || u.includes("redd.it")) return "reddit";
  return null;
}

/** Open the site's sign-in window right here, then run `then` once it is connected. */
export async function signInThen(url: string, then: () => void) {
  const id = siteFor(url);
  if (!id) {
    app.view = "settings";
    return;
  }
  toast("Sign in in the window that opened. Your download starts by itself after.");
  await guard(api.connect(id));
  const t = setInterval(() => {
    if (app.accounts.find((a) => a.id === id)?.connected) {
      clearInterval(t);
      then();
    }
  }, 700);
  setTimeout(() => clearInterval(t), 10 * 60 * 1000);
}
