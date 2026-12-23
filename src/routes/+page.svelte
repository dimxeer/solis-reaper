<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api } from "$lib/api";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { app, init, active, guard, type View } from "$lib/state.svelte";
  import Icon from "$lib/Icon.svelte";
  import Logo from "$lib/Logo.svelte";
  import Home from "$lib/views/Download.svelte";
  import Queue from "$lib/views/Queue.svelte";
  import Library from "$lib/views/Library.svelte";
  import Tools from "$lib/views/Tools.svelte";
  import Settings from "$lib/views/Settings.svelte";
  import Mini from "$lib/views/Mini.svelte";
  import ToolSheet from "$lib/ToolSheet.svelte";

  const mini = typeof window !== "undefined" && getCurrentWindow().label === "mini";
  let ready = $state(false);
  let dragging = $state(false);
  let updateHidden = $state(false);
  let updating = $state(false);
  async function installUpdate() {
    if (!app.update) return;
    updating = true;
    const r = await guard(api.installUpdate(app.update.installer));
    if (r === undefined) updating = false;
  }

  const nav: { id: View; label: string; icon: string }[] = [
    { id: "download", label: "Home", icon: "home" },
    { id: "tools", label: "Tools", icon: "tools" },
    { id: "queue", label: "Downloads", icon: "queue" },
    { id: "library", label: "Library", icon: "library" },
  ];

  // engines that setup could not fetch (offline first run, blocked network…)
  const missing = $derived(app.engines.filter((e) => !e.found).map((e) => e.name));
  const activeCount = $derived(active().length);
  const running = $derived(app.jobs.filter((j) => j.status === "running"));
  const overall = $derived(running.length ? running.reduce((a, j) => a + j.progress, 0) / running.length : 0);

  onMount(() => {
    init().then(() => (ready = true));
    const keys = (e: KeyboardEvent) => {
      if (e.key === "Escape" && app.tool) app.tool = null;
      if (!e.ctrlKey || mini) return;
      const order: View[] = ["download", "tools", "queue", "library", "settings"];
      const n = Number(e.key);
      if (n >= 1 && n <= 5) {
        e.preventDefault();
        app.view = order[n - 1];
      }
    };
    window.addEventListener("keydown", keys);
    // drop a video/audio file anywhere → file tools
    const un = mini
      ? Promise.resolve(() => {})
      : getCurrentWebview().onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") dragging = true;
          else if (p.type === "leave") dragging = false;
          else if (p.type === "drop") {
            dragging = false;
            const file = p.paths[0];
            if (file) {
              app.view = "tools";
              app.tool = { id: "to_mp3", file };
            }
          }
        });
    return () => {
      window.removeEventListener("keydown", keys);
      un.then((f) => f());
    };
  });
</script>

{#if mini}
  {#if ready}<Mini />{/if}
{:else}
  <div class="shell">

    <header class="titlebar" data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region><Logo size={17} /><span data-tauri-drag-region>Solis Reaper</span>{#if app.version}<span class="ver" data-tauri-drag-region>v{app.version}</span>{/if}</div>
      <div class="drag" data-tauri-drag-region></div>
      <button class="wc" title="Mini window" onclick={() => api.setMini(true)}><Icon name="mini" size={15} /></button>
      <button class="wc" title="Minimize" onclick={() => api.win("minimize")}><Icon name="minus" size={16} /></button>
      <button class="wc" title="Maximize" onclick={() => api.win("maximize")}><Icon name="square" size={13} /></button>
      <button class="wc close" title="Close" onclick={() => api.win("close")}><Icon name="x" size={16} /></button>
    </header>

    <aside class="rail">
      <nav>
        {#each nav as n, i}
          <button class="nav" class:on={app.view === n.id} onclick={() => (app.view = n.id)} title="{n.label}  ·  Ctrl+{i + 1}" aria-label={n.label}>
            <Icon name={n.icon} size={20} />
            {#if n.id === "queue" && activeCount}<span class="badge">{activeCount}</span>{/if}
          </button>
        {/each}
      </nav>
      <button class="nav" class:on={app.view === "settings"} onclick={() => (app.view = "settings")} title="Settings  ·  Ctrl+5" aria-label="Settings">
        <Icon name="settings" size={20} />
      </button>
    </aside>

    <main>
      {#if app.update && !updateHidden}
        <div class="update">
          <span class="dot"></span>
          <span><b>Version {app.update.version} is ready</b> · you have {app.update.current}</span>
          <span class="grow"></span>
          <button class="btn sm ghost" onclick={() => (updateHidden = true)}>Later</button>
          {#if app.update.installer}
            <button class="btn sm primary lit-liquid" disabled={updating} onclick={installUpdate}>
              {#if updating}<span class="spin"><Icon name="loader" size={14} /></span>Updating…{:else}<Icon name="download" size={14} />Update now{/if}
            </button>
          {:else}
            <button class="btn sm" onclick={() => openUrl(app.update!.page)}>See what's new</button>
          {/if}
        </div>
      {/if}
      {#if app.setup.busy}
        <div class="banner">
          <span class="spin"><Icon name="loader" size={16} /></span>
          <span><b>Getting ready</b> · {app.setup.message} This happens only once.</span>
        </div>
      {:else if missing.length}
        <div class="banner">
          <Icon name="alert" size={16} />
          <span><b>Setup didn't finish</b> · Check your internet connection. Still needed: {missing.join(", ")}.</span>
          <span class="grow"></span>
          <button class="btn sm" onclick={() => guard(api.installEngines())}>Try again</button>
        </div>
      {/if}
      {#if ready}
        {#if app.view === "download"}<Home />
        {:else if app.view === "tools"}<Tools />
        {:else if app.view === "queue"}<Queue />
        {:else if app.view === "library"}<Library />
        {:else}<Settings />{/if}
      {/if}
    </main>

    {#if running.length && app.view !== "queue"}
      <button class="pill" onclick={() => (app.view = "queue")}>
        <span class="ring" style="--p:{overall}"></span>
        <span>{running.length} downloading</span>
        <span class="mono p">{Math.floor(overall)}%</span>
        <Icon name="chevron" size={14} />
      </button>
    {/if}

    {#if dragging}
      <div class="drop"><div><Icon name="file" size={34} stroke={1.4} /><b>Drop to convert or compress</b></div></div>
    {/if}
  </div>
  {#if app.tool}<ToolSheet />{/if}
{/if}

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.tone}">
      <Icon name={t.tone === "ok" ? "check" : t.tone === "err" ? "alert" : "spark"} size={16} />
      <span>{t.text}</span>
    </div>
  {/each}
</div>

<style>
  .shell {
    position: relative;
    height: 100vh;
    display: grid;
    grid-template-columns: 76px 1fr;
    grid-template-rows: 42px 1fr;
    overflow: hidden;
    z-index: 1;
  }
  .titlebar {
    grid-column: 1 / -1;
    position: relative;
    display: flex;
    align-items: center;
    padding-left: 22px;
    z-index: 2;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    font-weight: 650;
    letter-spacing: -0.01em;
    color: var(--text-2);
  }
  .ver {
    padding: 2px 7px;
    border-radius: var(--r-xs);
    background: var(--raised);
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    font-family: var(--mono);
  }
  .drag {
    flex: 1;
    height: 100%;
  }
  .wc {
    width: 46px;
    height: 42px;
    display: grid;
    place-items: center;
    color: var(--muted);
    transition: background var(--t-fast), color var(--t-fast);
  }
  .wc:hover {
    background: var(--raised-2);
    color: var(--text);
  }
  .wc.close:hover {
    background: #e81123;
    color: #fff;
  }
  .rail {
    position: relative;
    z-index: 2;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    margin: 6px 0 14px 14px;
    padding: 10px 0;
    border-radius: var(--r-lg);
    background: rgba(25, 25, 27, 0.8);
    box-shadow: var(--hair), var(--card-edge), 0 16px 40px rgba(0, 0, 0, 0.45);
    backdrop-filter: blur(20px);
  }
  nav {
    display: grid;
    gap: 8px;
  }
  .nav {
    position: relative;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    border-radius: var(--r-sm);
    color: var(--muted);
    transition: background var(--t-fast), color var(--t-fast), transform var(--t-fast) var(--ease);
  }
  .nav:hover {
    color: var(--text);
    background: var(--raised-2);
  }
  .nav:active {
    transform: scale(0.94);
  }
  .nav.on {
    color: #fff;
    background: radial-gradient(130% 70% at 50% 110%, rgb(var(--lit) / 0.5), rgb(var(--lit) / 0) 70%), var(--raised);
    box-shadow: inset 0 -8px 16px -6px rgb(var(--lit)), inset 0 0 0 0.5px var(--line-2);
  }
  .nav.on::before {
    content: "";
    position: absolute;
    left: -15px;
    top: 12px;
    bottom: 12px;
    width: 4px;
    border-radius: 0 4px 4px 0;
    background: var(--rose);
    box-shadow: 0 0 12px 2px rgba(255, 59, 122, 0.7);
  }
  .badge {
    position: absolute;
    top: -4px;
    right: -6px;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--rose);
    color: #fff;
    font-size: 10.5px;
    font-weight: 750;
    display: grid;
    place-items: center;
    box-shadow: 0 0 0 3px var(--bg);
  }
  main {
    position: relative;
    z-index: 1;
    min-height: 0;
    overflow: auto;
  }
  .banner {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin: var(--s4) var(--s8) 0;
    padding: 12px 16px;
    border-radius: var(--r-md);
    background: var(--rose-soft);
    color: var(--rose-hi);
    font-size: var(--fs-sm);
  }
  .update {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin: var(--s4) var(--s8) 0;
    padding: 10px 10px 10px 16px;
    border-radius: var(--r-md);
    background: radial-gradient(120% 90% at 0% 50%, rgb(var(--lit) / 0.14), transparent 60%), var(--panel);
    box-shadow: var(--hair), var(--card-edge);
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .update b {
    color: var(--text);
  }
  .grow {
    flex: 1;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    corner-shape: round;
    background: var(--rose);
    box-shadow: 0 0 10px 2px rgb(var(--lit) / 0.6);
  }
  .pill {
    position: absolute;
    left: 50%;
    bottom: 18px;
    z-index: 5;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 16px 0 10px;
    border-radius: 18px;
    background: rgba(28, 28, 32, 0.88);
    backdrop-filter: blur(20px);
    box-shadow: var(--sh-3);
    font-size: var(--fs-sm);
    font-weight: 600;
    animation: rise var(--t-med) var(--spring);
  }
  .ring {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    corner-shape: round;
    background: conic-gradient(var(--rose) calc(var(--p) * 1%), var(--raised-2) 0);
    -webkit-mask: radial-gradient(circle, transparent 7px, #000 8px);
    mask: radial-gradient(circle, transparent 7px, #000 8px);
  }
  .p {
    color: var(--muted);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translate(-50%, 14px);
    }
  }
  .drop {
    position: absolute;
    inset: 12px;
    z-index: 20;
    display: grid;
    place-items: center;
    border-radius: var(--r-xl);
    background: rgba(5, 5, 6, 0.75);
    backdrop-filter: blur(8px);
    box-shadow: inset 0 0 0 2px var(--rose-line);
    color: var(--rose-hi);
  }
  .drop div {
    display: grid;
    justify-items: center;
    gap: 10px;
  }
  .toasts {
    position: fixed;
    right: 20px;
    bottom: 20px;
    display: grid;
    gap: 8px;
    z-index: 60;
    pointer-events: none;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 420px;
    padding: 12px 16px;
    border-radius: var(--r-md);
    background: var(--raised-2);
    box-shadow: var(--sh-3);
    font-size: var(--fs-sm);
    animation: up var(--t-med) var(--spring);
  }
  .toast :global(svg) {
    color: var(--rose);
  }
  .toast.ok :global(svg) {
    color: var(--ok);
  }
  .toast.err {
    color: #ffd0d5;
  }
  .toast.err :global(svg) {
    color: var(--err);
  }
  @keyframes up {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.97);
    }
  }
</style>
