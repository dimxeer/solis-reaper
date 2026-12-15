<script lang="ts">
  import { api, extractUrls, type NewJob } from "./api";
  import { app, guard, toast } from "./state.svelte";
  import { TOOLS } from "./tools";
  import Icon from "./Icon.svelte";

  const t = $derived(TOOLS.find((x) => x.id === app.tool?.id)!);
  let url = $state(app.tool?.url ?? "");
  let file = $state(app.tool?.file ?? "");
  let start = $state("");
  let end = $state("");
  let size = $state(16);
  const fileTools = TOOLS.filter((x) => x.input === "file");

  const name = $derived(file.split(/[\\/]/).pop() ?? "");
  const validLink = $derived(extractUrls(url).length > 0);
  const ready = $derived(t?.input === "file" ? !!file : validLink);

  function close() {
    app.tool = null;
  }

  async function chooseFile() {
    const p = await guard(api.pickMedia());
    if (p) file = p;
  }

  async function paste() {
    const text = (await guard(api.clipboard())) ?? "";
    const u = extractUrls(text)[0];
    if (u) url = u;
    else toast("No link in the clipboard");
  }

  async function run() {
    let job: NewJob;
    if (t.input === "file") {
      job = { url: file, kind: "video", playlist: false, tool: t.id, target_mb: size, title: `${t.title} · ${name}` };
    } else {
      const u = extractUrls(url)[0];
      job =
        t.id === "audio"
          ? { url: u, kind: "audio", playlist: false }
          : { url: u, kind: "video", playlist: false, tool: t.id, start, end };
    }
    const r = await guard(api.enqueue([job]));
    if (r) {
      toast(`${t.title} started`, "ok");
      close();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={close}>
  <div class="sheet" role="dialog" tabindex="-1" aria-label={t.title} onclick={(e) => e.stopPropagation()}>
    <header>
      <span class="ico" style="--tint:{t.tint}"><Icon name={t.icon} size={22} /></span>
      <div>
        <h2>{t.title}</h2>
        <p>{t.sub}</p>
      </div>
      <button class="btn icon ghost" onclick={close} title="Close (Esc)"><Icon name="x" /></button>
    </header>

    {#if t.input === "file"}
      <div class="switcher">
        {#each fileTools as ft}
          <button class:on={ft.id === t.id} onclick={() => (app.tool = { id: ft.id, file })}>{ft.title}</button>
        {/each}
      </div>
      <button class="filebox" onclick={chooseFile}>
        <Icon name="file" size={22} stroke={1.5} />
        {#if file}
          <span class="fname" title={file}>{name}</span><span class="chg">Change</span>
        {:else}
          <span>Choose a video or audio file, or drop it on the window</span>
        {/if}
      </button>
      {#if t.id === "compress"}
        <div class="field-row">
          <span class="label">Fit under</span>
          <div class="seg">
            {#each [[16, "WhatsApp · 16 MB"], [25, "Discord · 25 MB"], [50, "50 MB"], [100, "100 MB"]] as [v, l]}
              <button class:on={size === v} onclick={() => (size = Number(v))}>{l}</button>
            {/each}
          </div>
        </div>
      {/if}
      <p class="note">The new file is saved next to the original. Your original is never changed.</p>
    {:else}
      <div class="linkbox">
        <Icon name="link" size={18} />
        <input bind:value={url} placeholder="Paste a video link" spellcheck="false" onkeydown={(e) => e.key === "Enter" && ready && run()} />
        <button class="btn sm" onclick={paste}><Icon name="paste" size={14} />Paste</button>
      </div>
      {#if t.id === "clip"}
        <div class="times">
          <label><span class="label">From</span><input class="field mono" bind:value={start} placeholder="0:00" /></label>
          <span class="dash">→</span>
          <label><span class="label">To</span><input class="field mono" bind:value={end} placeholder="end" /></label>
        </div>
        <p class="note">Use minutes:seconds, like 1:30. Leave "To" empty to keep everything until the end.</p>
      {/if}
    {/if}

    <footer>
      <button class="btn ghost" onclick={close}>Cancel</button>
      <button class="btn primary lit-liquid lg" disabled={!ready} onclick={run}><Icon name="arrow" size={17} />Start</button>
    </footer>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.55);
    backdrop-filter: blur(6px);
    animation: fade var(--t-med) var(--ease);
  }
  .sheet {
    width: min(560px, calc(100vw - 48px));
    display: grid;
    gap: var(--s4);
    padding: var(--s6);
    border-radius: var(--r-xl);
    background: linear-gradient(180deg, #1c1c20, #111113);
    box-shadow: var(--sh-3);
    animation: pop var(--t-med) var(--spring);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s4);
  }
  header div {
    flex: 1;
  }
  h2 {
    margin: 0;
    font-size: var(--fs-xl);
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  header p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .ico {
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    border-radius: 18px;
    color: var(--tint);
    background: color-mix(in srgb, var(--tint) 14%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--tint) 30%, transparent);
  }
  .switcher {
    display: flex;
    gap: 6px;
  }
  .switcher button {
    height: 30px;
    padding: 0 12px;
    border-radius: 11px;
    background: var(--raised);
    color: var(--muted);
    font-size: var(--fs-xs);
    font-weight: 600;
  }
  .switcher button.on {
    background: #ececf0;
    color: #0b0b0d;
  }
  .filebox {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-height: 74px;
    padding: 0 var(--s5);
    border-radius: var(--r-md);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    color: var(--muted);
    text-align: left;
  }
  .filebox:hover {
    box-shadow: inset 0 0 0 1.5px var(--rose-line);
  }
  .fname {
    flex: 1;
    color: var(--text);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chg {
    color: var(--rose-hi);
    font-size: var(--fs-sm);
  }
  .linkbox {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 56px;
    padding: 0 8px 0 16px;
    border-radius: var(--r-md);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    color: var(--muted);
  }
  .linkbox:focus-within {
    box-shadow: inset 0 0 0 1.5px var(--rose-line), 0 0 0 4px var(--rose-soft);
  }
  .linkbox input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    outline: none;
    color: var(--text);
    font-size: var(--fs-lg);
    user-select: text;
  }
  .linkbox input:focus-visible {
    box-shadow: none;
  }
  .times {
    display: flex;
    align-items: flex-end;
    gap: var(--s3);
  }
  .times label {
    display: grid;
    gap: 6px;
    width: 140px;
  }
  .times input {
    user-select: text;
  }
  .dash {
    padding-bottom: 9px;
    color: var(--faint);
  }
  .field-row {
    display: grid;
    gap: 8px;
  }
  .note {
    margin: -4px 0 0;
    color: var(--faint);
    font-size: var(--fs-xs);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: var(--s2);
    padding-top: var(--s2);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(12px) scale(0.97);
    }
  }
</style>
