<script lang="ts">
  import { api, extractUrls } from "../api";
  import { app, guard, toast } from "../state.svelte";
  import Icon from "../Icon.svelte";
  import Logo from "../Logo.svelte";

  const running = $derived(app.jobs.filter((j) => j.status === "running"));
  const queued = $derived(app.jobs.filter((j) => j.status === "queued").length);
  const current = $derived(running[0]);
  const overall = $derived(running.length ? running.reduce((a, j) => a + j.progress, 0) / running.length : 0);
  const lastDone = $derived([...app.jobs].filter((j) => j.status === "done").sort((a, b) => b.created - a.created)[0]);

  async function pasteAndGo() {
    const text = (await guard(api.clipboard())) ?? "";
    const urls = extractUrls(text);
    if (!urls.length) return toast("No link in the clipboard");
    await guard(api.enqueue(urls.map((url) => ({ url, kind: "video", playlist: false }))));
  }
</script>

<div class="mini" data-tauri-drag-region>
  <div class="head" data-tauri-drag-region>
    <span class="logo" data-tauri-drag-region><Logo size={15} />Solis Reaper</span>
    <span class="state" data-tauri-drag-region>
      {#if running.length}{running.length} active{queued ? ` · ${queued} waiting` : ""}{:else}Idle{/if}
    </span>
    <button class="btn icon ghost" title="Open full window" onclick={() => api.setMini(false)}><Icon name="expand" size={15} /></button>
    <button class="btn icon ghost" title="Hide to tray" onclick={() => api.win("close")}><Icon name="x" size={15} /></button>
  </div>

  <div class="now" data-tauri-drag-region>
    {#if current}
      <div class="t" title={current.title}>{current.title}</div>
      <div class="bar busy"><i style="width:{Math.max(overall, 2)}%"></i></div>
      <div class="sub mono"><span>{Math.floor(overall)}%</span><span>{current.speed}{current.eta ? ` · ${current.eta}` : ""}</span></div>
    {:else if lastDone}
      <div class="t done" title={lastDone.title}><Icon name="check" size={14} />{lastDone.title}</div>
      <div class="sub"><button class="link" onclick={() => guard(api.reveal(lastDone.output))}>Show in folder</button></div>
    {:else}
      <div class="t dim">Copy a link, then press Paste</div>
    {/if}
  </div>

  <button class="btn primary paste" onclick={pasteAndGo}><Icon name="paste" size={15} />Paste &amp; download</button>
</div>

<style>
  :global(html),
  :global(body) {
    background: transparent;
  }
  .mini {
    height: 100vh;
    display: grid;
    grid-template-rows: auto 1fr auto;
    gap: 8px;
    padding: 10px 12px 12px;
    background: linear-gradient(180deg, var(--raised), var(--panel));
    border-radius: 14px;
    box-shadow: inset 0 0 0 1px var(--line-2);
    overflow: hidden;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 750;
    letter-spacing: -0.02em;
  }
  .state {
    flex: 1;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .head .btn.icon {
    width: 26px;
    height: 26px;
  }
  .now {
    display: grid;
    gap: 6px;
    align-content: center;
    min-width: 0;
  }
  .t {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-sm);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t.done {
    color: var(--ok);
  }
  .t.dim {
    color: var(--muted);
    font-weight: 500;
  }
  .sub {
    display: flex;
    justify-content: space-between;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .link {
    color: var(--rose-hi);
    font-size: var(--fs-xs);
  }
  .paste {
    height: 32px;
  }
</style>
