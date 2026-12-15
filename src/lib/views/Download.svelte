<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api, extractUrls, fmtDuration, type Kind, type ProbeInfo } from "../api";
  import { signInThen, app, active, guard, toast } from "../state.svelte";
  import Icon from "../Icon.svelte";
  import JobCard from "../JobCard.svelte";
  import { TOOLS } from "../tools";

  let input = $state("");
  let probing = $state(false);
  let info = $state<ProbeInfo | null>(null);
  let error = $state("");
  let kind = $state<Kind>("video");
  let quality = $state("best");
  let playlist = $state(true);
  let batchKind = $state<Kind>("video");
  let suggestion = $state("");
  let lastClip = "";
  let field: HTMLInputElement | undefined = $state();
  let probeToken = 0;

  const urls = $derived(extractUrls(input));
  const isBatch = $derived(urls.length > 1);
  const isSpotify = $derived(info?.engine === "spotify");
  const isGallery = $derived(info?.kind === "gallery" || info?.kind === "image");
  const multi = $derived(info?.kind === "playlist" || info?.kind === "gallery");

  const qualities = $derived.by(() => {
    const std = [2160, 1440, 1080, 720, 480, 360];
    const hs = info?.heights?.length ? std.filter((h) => info!.heights.some((x) => x >= h * 0.95)) : [2160, 1080, 720, 480];
    return [{ v: "best", l: "Best available" }, ...hs.map((h) => ({ v: String(h), l: h >= 2160 ? "4K · 2160p" : h === 1440 ? "2K · 1440p" : `${h}p` }))];
  });

  const recent = $derived(
    [...app.jobs].sort((a, b) => b.created - a.created).slice(0, 4),
  );

  function reset() {
    info = null;
    error = "";
    probeToken++;
    probing = false;
  }

  async function analyze(u = urls[0]) {
    if (!u) {
      error = "Paste a link from YouTube, Instagram, TikTok, Spotify, Pinterest, X, Facebook…";
      return;
    }
    const token = ++probeToken;
    probing = true;
    error = "";
    info = null;
    try {
      const r = await api.probe(u);
      if (token !== probeToken) return;
      info = r;
      kind = r.engine === "spotify" || r.kind === "audio" ? "audio" : r.kind === "image" || r.kind === "gallery" ? "image" : "video";
      quality = app.settings?.video_quality ?? "best";
      if (!qualities.some((q) => q.v === quality)) quality = "best";
      playlist = r.kind === "playlist" || r.kind === "gallery";
    } catch (e) {
      if (token !== probeToken) return;
      error = String(e);
    } finally {
      if (token === probeToken) probing = false;
    }
  }

  async function download() {
    if (isBatch) {
      const jobs = urls.map((url) => ({ url, kind: batchKind, playlist: false }));
      const r = await guard(api.enqueue(jobs));
      if (r) {
        toast(`${r.length} downloads added`, "ok");
        input = "";
      }
      return;
    }
    const url = info?.url ?? urls[0];
    if (!url) return analyze();
    const r = await guard(
      api.enqueue([
        {
          url,
          kind,
          quality: kind === "video" ? quality : undefined,
          playlist: multi ? playlist : false,
          title: info?.title,
          thumbnail: info?.thumbnail,
          count: multi && playlist ? info?.count : info ? 1 : undefined,
        },
      ]),
    );
    if (r) {
      toast("Added to downloads", "ok");
      input = "";
      reset();
    }
  }

  async function paste() {
    const text = await guard(api.clipboard());
    if (!text?.trim()) return toast("Clipboard is empty");
    use(text);
  }

  function use(text: string) {
    input = text.trim();
    suggestion = "";
    lastClip = text.trim();
    const found = extractUrls(input);
    if (found.length === 1) analyze(found[0]);
    else reset();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      if (e.ctrlKey || info || isBatch) download();
      else analyze();
    } else if (e.key === "Escape") {
      input = "";
      reset();
    }
  }

  async function checkClipboard() {
    if (!app.settings?.watch_clipboard || input) return;
    const text = (await api.clipboard().catch(() => "")).trim();
    if (!text || text === lastClip) return;
    lastClip = text;
    const found = extractUrls(text);
    if (found.length) suggestion = found.length > 1 ? text : found[0];
  }

  onMount(() => {
    field?.focus();
    checkClipboard();
    const un = getCurrentWindow().onFocusChanged(({ payload }) => payload && checkClipboard());
    const onPaste = (e: ClipboardEvent) => {
      if (document.activeElement?.tagName === "INPUT" || document.activeElement?.tagName === "TEXTAREA") return;
      const t = e.clipboardData?.getData("text") ?? "";
      if (t) use(t);
    };
    window.addEventListener("paste", onPaste);
    return () => {
      un.then((f) => f());
      window.removeEventListener("paste", onPaste);
    };
  });
</script>

<section class="wrap">
  <div class="hero">
    <header>
      <h1>Paste a link.<br /><span>Get the file.</span></h1>
      <p>YouTube, Instagram, TikTok, Facebook, X, Pinterest, Spotify and 1,800+ more.</p>
    </header>

  {#if suggestion}
    <button class="suggest" onclick={() => use(suggestion)}>
      <Icon name="link" size={16} />
      <span class="lbl">Copied link</span>
      <span class="u">{suggestion.split("\n")[0]}</span>
      <span class="go">Use it</span>
      <span class="close" role="button" tabindex="0" onclick={(e) => { e.stopPropagation(); suggestion = ""; }} onkeydown={() => {}}>
        <Icon name="x" size={14} />
      </span>
    </button>
  {/if}

  <div class="omnibox beam" class:focus={probing}>
    <Icon name="link" size={20} />
    <input
      bind:this={field}
      bind:value={input}
      onkeydown={onKey}
      oninput={() => { if (!urls.length || (info && info.url !== urls[0])) reset(); }}
      placeholder="Paste one link or many"
      spellcheck="false"
      autocomplete="off"
    />
    {#if input}
      <button class="btn icon ghost" title="Clear (Esc)" onclick={() => { input = ""; reset(); field?.focus(); }}><Icon name="x" /></button>
    {/if}
    <button class="btn" onclick={paste}><Icon name="paste" size={16} />Paste</button>
    {#if !info && !isBatch}
      <button class="btn primary lit-liquid" onclick={() => analyze()} disabled={probing || !urls.length}>
        {#if probing}<span class="spin"><Icon name="loader" size={16} /></span>Reading link{:else}<Icon name="search" size={16} />Analyze{/if}
      </button>
    {/if}
  </div>
  </div>

  {#if error}
    <div class="notice err"><Icon name="alert" size={16} /><span class="selectable">{error}</span>
      {#if error.includes("signed in")}<button class="btn sm" onclick={() => signInThen(urls[0], () => analyze())}>Sign in &amp; continue</button>
      {:else if urls[0]}<button class="btn sm" onclick={() => { const u = urls[0]; reset(); input = u; download(); }}>Try downloading anyway</button>{/if}
    </div>
  {/if}

  {#if probing}
    <div class="card preview skeleton">
      <div class="ph-thumb"></div>
      <div class="ph-lines"><i></i><i></i><i></i></div>
    </div>
  {/if}

  {#if isBatch}
    <div class="card batch">
      <div class="batch-head">
        <div>
          <h3>{urls.length} links</h3>
          <p>Each link is added as its own download.</p>
        </div>
        <div class="seg">
          <button class:on={batchKind === "video"} onclick={() => (batchKind = "video")}><Icon name="video" size={15} />Video</button>
          <button class:on={batchKind === "audio"} onclick={() => (batchKind = "audio")}><Icon name="audio" size={15} />Audio</button>
          <button class:on={batchKind === "image"} onclick={() => (batchKind = "image")}><Icon name="image" size={15} />Images</button>
        </div>
      </div>
      <ol class="links mono">
        {#each urls as u}<li>{u}</li>{/each}
      </ol>
      <div class="go-row">
        <button class="btn primary lit-liquid lg" onclick={download}><Icon name="download" size={18} />Download all {urls.length}</button>
      </div>
    </div>
  {:else if info}
    <div class="card preview">
      <div class="thumb" class:square={isSpotify}>
        {#if info.thumbnail}
          <img src={info.thumbnail} alt="" referrerpolicy="no-referrer" />
        {:else}
          <Icon name={kind} size={34} />
        {/if}
        {#if info.duration}<span class="dur mono">{fmtDuration(info.duration)}</span>{/if}
        {#if multi}<span class="dur mono">{info.count}{info.count >= 40 && info.engine === "gallery-dl" ? "+" : ""} items</span>{/if}
      </div>

      <div class="details">
        <div class="chips">
          <span class="chip pink">{info.site}</span>
          <span class="chip">{info.kind === "playlist" ? (isSpotify ? "Tracks" : "Playlist") : info.kind === "gallery" ? "Gallery" : info.kind}</span>
        </div>
        <h2 class="selectable" title={info.title}>{info.title || "Untitled"}</h2>
        {#if info.uploader}<p class="by">{info.uploader}</p>{/if}

        <div class="opts">
          {#if !isSpotify}
            <div class="opt">
              <span class="label">Save as</span>
              <div class="seg">
                {#if !isGallery || info.kind === "gallery"}
                  <button class:on={kind === "video"} onclick={() => (kind = "video")}><Icon name="video" size={15} />Video</button>
                  <button class:on={kind === "audio"} onclick={() => (kind = "audio")}><Icon name="audio" size={15} />Audio</button>
                {/if}
                {#if isGallery}
                  <button class:on={kind === "image"} onclick={() => (kind = "image")}><Icon name="image" size={15} />{info.kind === "gallery" ? "All media" : "Original"}</button>
                {/if}
              </div>
            </div>
          {/if}
          {#if kind === "video" && !isGallery}
            <div class="opt">
              <span class="label">Quality</span>
              <select class="field" bind:value={quality}>
                {#each qualities as q}<option value={q.v}>{q.l}</option>{/each}
              </select>
            </div>
          {/if}
          {#if kind === "audio"}
            <div class="opt">
              <span class="label">Format</span>
              <span class="chip">{(app.settings?.audio_format ?? "mp3").toUpperCase()} · best quality</span>
            </div>
          {/if}
          {#if multi && !isSpotify && info.kind === "playlist"}
            <label class="opt toggle">
              <button class="switch" class:on={playlist} onclick={() => (playlist = !playlist)} aria-label="Download whole playlist"></button>
              <span>Whole playlist ({info.count})</span>
            </label>
          {/if}
        </div>

        {#if multi && info.entries.length}
          <div class="entries">
            {#each info.entries.slice(0, 8) as e}
              <div class="entry" title={e.title}>
                {#if e.thumbnail}<img src={e.thumbnail} alt="" loading="lazy" referrerpolicy="no-referrer" />{/if}
                <span>{e.title}</span>
              </div>
            {/each}
          </div>
        {/if}

        <div class="go-row">
          <span class="dest" title={app.settings?.save_dir}><Icon name="folder" size={15} />{app.settings?.save_dir}</span>
          <button class="btn primary lit-liquid lg" onclick={download}>
            <Icon name="download" size={18} />Download{multi && playlist ? ` ${info.count}` : ""}
          </button>
        </div>
      </div>
    </div>
  {/if}

  {#if !info && !isBatch && !probing}
    <section class="tools">
      <div class="sec-head"><h3>Tools</h3><span>Things you do every day, one click away</span></div>
      <div class="grid">
        {#each TOOLS as t}
          <button class="tool" style="--tint:{t.tint}" onclick={() => (app.tool = { id: t.id, url: urls[0] })}>
            <span class="ico"><Icon name={t.icon} size={20} /></span>
            <span class="tt">{t.title}</span>
            <span class="ts">{t.sub}</span>
            <span class="go"><Icon name="arrow" size={15} /></span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if recent.length}
    <div class="recent">
      <div class="recent-head">
        <h3>Recent</h3>
        <button class="btn ghost sm" onclick={() => (app.view = "queue")}>All downloads ({active().length} active)</button>
      </div>
      <div class="list">
        {#each recent as j (j.id)}<JobCard job={j} />{/each}
      </div>
    </div>
  {/if}
</section>

<style>
  .wrap {
    max-width: 980px;
    margin: 0 auto;
    padding: var(--s8) var(--s8) var(--s10);
    display: grid;
    gap: var(--s5);
  }
  .hero {
    position: relative;
    display: grid;
    gap: var(--s6);
    padding: var(--s8) var(--s8) var(--s6);
    border-radius: var(--r-xl);
    background: radial-gradient(90% 60% at 50% 120%, rgb(var(--lit) / 0.16), transparent 70%), rgba(25, 25, 27, 0.82);
    box-shadow: var(--hair), var(--card-edge), 0 16px 40px rgba(0, 0, 0, 0.45);
    backdrop-filter: blur(6px);
    overflow: hidden;
  }
  .hero header {
    position: relative;
  }
  .hero h1 {
    margin: 0;
    font-size: var(--fs-3xl);
    font-weight: 500;
    line-height: 1.08;
    letter-spacing: -0.035em;
  }
  .hero h1 span {
    color: var(--muted);
  }
  .hero p {
    margin: 12px 0 0;
    color: var(--muted);
  }
  .sec-head {
    display: flex;
    align-items: baseline;
    gap: var(--s3);
    margin-bottom: var(--s3);
  }
  h3 {
    margin: 0;
    font-size: var(--fs-xl);
    font-weight: 550;
    letter-spacing: -0.02em;
  }
  .sec-head span {
    color: var(--faint);
    font-size: var(--fs-sm);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(178px, 1fr));
    gap: var(--s3);
  }
  .tool {
    position: relative;
    display: grid;
    align-content: start;
    gap: 4px;
    min-height: 132px;
    padding: var(--s4);
    border-radius: var(--r-lg);
    background: var(--panel);
    box-shadow: var(--hair), var(--card-edge);
    text-align: left;
    transition: transform var(--t-med) var(--ease), box-shadow var(--t-med), background var(--t-med);
  }
  .tool:hover {
    transform: translateY(-3px);
    background: radial-gradient(120% 70% at 50% 115%, color-mix(in srgb, var(--tint) 22%, transparent), transparent 70%), var(--raised);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--tint) 35%, transparent), 0 20px 40px -20px color-mix(in srgb, var(--tint) 45%, transparent);
  }
  .tool .ico {
    width: 42px;
    height: 42px;
    display: grid;
    place-items: center;
    margin-bottom: 10px;
    border-radius: 14px;
    color: var(--tint);
    background: color-mix(in srgb, var(--tint) 13%, transparent);
  }
  .tt {
    font-weight: 600;
  }
  .ts {
    color: var(--muted);
    font-size: var(--fs-xs);
  }
  .tool .go {
    position: absolute;
    top: 16px;
    right: 16px;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 11px;
    background: #ececf0;
    color: #0b0b0d;
    opacity: 0;
    transform: scale(0.8);
    transition: opacity var(--t-fast), transform var(--t-med) var(--spring);
  }
  .tool:hover .go {
    opacity: 1;
    transform: none;
  }
  .omnibox {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 60px;
    padding: 0 10px 0 18px;
    border-radius: var(--r-lg);
    background: rgba(5, 5, 6, 0.7);
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--muted);
    position: relative;
    transition: box-shadow var(--t-med);
  }
  .omnibox:focus-within,
  .omnibox.focus {
    box-shadow: var(--sh-2), inset 0 0 0 1px var(--rose-line), 0 0 0 4px var(--rose-soft);
  }
  .omnibox input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: none;
    outline: none;
    color: var(--text);
    font-size: var(--fs-lg);
    user-select: text;
  }
  .omnibox input::placeholder {
    color: var(--faint);
  }
  .omnibox input:focus-visible {
    box-shadow: none;
  }
  .suggest {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 10px 12px 10px 16px;
    border-radius: var(--r-md);
    background: var(--rose-soft);
    box-shadow: inset 0 0 0 1px var(--rose-line);
    color: var(--rose-hi);
    text-align: left;
    animation: drop var(--t-med) var(--ease);
  }
  .suggest .lbl {
    font-weight: 620;
    font-size: var(--fs-sm);
  }
  .suggest .u {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
    font-size: var(--fs-sm);
  }
  .suggest .go {
    font-weight: 650;
    font-size: var(--fs-sm);
  }
  .suggest .close {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    color: var(--muted);
  }
  .suggest .close:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
  .notice {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 12px 16px;
    border-radius: var(--r-md);
    font-size: var(--fs-sm);
  }
  .notice span {
    flex: 1;
  }
  .notice.err {
    background: var(--err-soft);
    color: var(--err);
    box-shadow: inset 0 0 0 1px rgba(255, 107, 122, 0.25);
  }
  .preview {
    display: grid;
    grid-template-columns: 300px 1fr;
    gap: var(--s6);
    padding: var(--s5);
    animation: drop var(--t-med) var(--ease);
  }
  .thumb {
    position: relative;
    aspect-ratio: 16 / 9;
    border-radius: var(--r-md);
    background: var(--raised-2);
    overflow: hidden;
    display: grid;
    place-items: center;
    color: var(--faint);
  }
  .thumb.square {
    aspect-ratio: 1;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .dur {
    position: absolute;
    right: 8px;
    bottom: 8px;
    padding: 2px 7px;
    border-radius: var(--r-xs);
    background: rgba(0, 0, 0, 0.75);
    font-size: var(--fs-xs);
    color: #fff;
  }
  .details {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  .chips {
    display: flex;
    gap: 6px;
  }
  .chips .chip:last-child {
    text-transform: capitalize;
  }
  h2 {
    margin: 0;
    font-size: var(--fs-xl);
    font-weight: 650;
    line-height: 1.25;
    letter-spacing: -0.01em;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .by {
    margin: -6px 0 0;
    color: var(--muted);
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--s5);
    margin-top: var(--s1);
  }
  .opt {
    display: grid;
    gap: 6px;
  }
  .opt select {
    width: 170px;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 36px;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .entries {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
    max-height: 120px;
    overflow: auto;
  }
  .entry {
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
    padding: 4px;
    border-radius: var(--r-xs);
    background: var(--bg-2);
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .entry img {
    width: 36px;
    height: 24px;
    object-fit: cover;
    border-radius: 4px;
    flex: none;
  }
  .entry span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .go-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--s4);
    margin-top: auto;
    padding-top: var(--s2);
  }
  .dest {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-xs);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .skeleton .ph-thumb {
    aspect-ratio: 16/9;
    border-radius: var(--r-md);
    background: var(--raised);
    animation: pulse 1.2s ease-in-out infinite;
  }
  .ph-lines {
    display: grid;
    gap: 12px;
    align-content: start;
    padding-top: 8px;
  }
  .ph-lines i {
    height: 14px;
    border-radius: 6px;
    background: var(--raised);
    animation: pulse 1.2s ease-in-out infinite;
  }
  .ph-lines i:nth-child(1) {
    width: 30%;
  }
  .ph-lines i:nth-child(2) {
    width: 85%;
    height: 22px;
  }
  .ph-lines i:nth-child(3) {
    width: 45%;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
  .batch {
    padding: var(--s5);
    display: grid;
    gap: var(--s4);
  }
  .batch-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s4);
  }
  .batch h3 {
    margin: 0;
    font-size: var(--fs-lg);
  }
  .batch p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .links {
    margin: 0;
    padding: 10px 10px 10px 34px;
    max-height: 200px;
    overflow: auto;
    border-radius: var(--r-sm);
    background: var(--bg-2);
    box-shadow: var(--inset);
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .links li {
    padding: 3px 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .recent {
    display: grid;
    gap: var(--s3);
    margin-top: var(--s3);
  }
  .recent-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .list {
    display: grid;
    gap: var(--s2);
  }
  @media (max-width: 960px) {
    .preview {
      grid-template-columns: 220px 1fr;
    }
  }
</style>
