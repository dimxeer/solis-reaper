<script lang="ts">
  import { api, fmtAgo } from "../api";
  import { app, guard } from "../state.svelte";
  import Icon from "../Icon.svelte";

  let q = $state("");
  let confirmClear = $state(false);
  const items = $derived(
    app.history.filter((h) => !q || `${h.title} ${h.site} ${h.url}`.toLowerCase().includes(q.toLowerCase())),
  );
  const bad = $state<Record<string, boolean>>({});
</script>

<section class="wrap">
  <header>
    <div>
      <h1>Library</h1>
      <p>{app.history.length} saved {app.history.length === 1 ? "item" : "items"}</p>
    </div>
    <div class="tools">
      <div class="search">
        <Icon name="search" size={16} />
        <input bind:value={q} placeholder="Search your downloads" spellcheck="false" />
      </div>
      {#if app.history.length}
        {#if confirmClear}
          <button class="btn sm" onclick={() => { guard(api.removeHistory(null)); confirmClear = false; }}>Yes, clear list</button>
          <button class="btn sm ghost" onclick={() => (confirmClear = false)}>Keep</button>
        {:else}
          <button class="btn sm ghost" onclick={() => (confirmClear = true)} title="Files on disk are kept">Clear list</button>
        {/if}
      {/if}
    </div>
  </header>

  {#if items.length}
    <div class="grid">
      {#each items as h (h.id)}
        <article class="item">
          <button class="thumb" onclick={() => guard(h.files === 1 ? api.openFile(h.path) : api.reveal(h.path))} title={h.files === 1 ? "Open" : "Open folder"}>
            {#if h.thumbnail && !bad[h.id]}
              <img src={h.thumbnail} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => (bad[h.id] = true)} />
            {:else}
              <Icon name={h.kind === "audio" ? "audio" : h.kind === "image" ? "image" : "video"} size={26} />
            {/if}
            {#if h.files > 1}<span class="count mono">{h.files}</span>{/if}
          </button>
          <div class="info">
            <h4 title={h.title}>{h.title}</h4>
            <div class="meta">
              <span>{h.site}</span><span>·</span><span>{fmtAgo(h.finished_at)}</span>
            </div>
          </div>
          <div class="acts">
            <button class="btn icon ghost" title="Show in folder" onclick={() => guard(api.reveal(h.path))}><Icon name="folder" size={16} /></button>
            <button class="btn icon ghost" title="Download again" onclick={() => guard(api.enqueue([{ url: h.url, kind: h.kind as any, playlist: h.files > 1, title: h.title, thumbnail: h.thumbnail }]))}><Icon name="retry" size={16} /></button>
            <button class="btn icon ghost" title="Remove from list (keeps the file)" onclick={() => guard(api.removeHistory(h.id))}><Icon name="x" size={16} /></button>
          </div>
        </article>
      {/each}
    </div>
  {:else}
    <div class="empty card">
      <Icon name="library" size={34} stroke={1.4} />
      <h3>{q ? "No matches" : "Your library is empty"}</h3>
      <p>{q ? "Try another word." : "Finished downloads are listed here so you can find them again."}</p>
    </div>
  {/if}
</section>

<style>
  .wrap {
    max-width: 1100px;
    margin: 0 auto;
    padding: var(--s8);
    display: grid;
    gap: var(--s5);
  }
  header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--s4);
  }
  h1 {
    margin: 0;
    font-size: var(--fs-2xl);
    letter-spacing: -0.02em;
  }
  header p {
    margin: 4px 0 0;
    color: var(--muted);
  }
  .tools {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }
  .search {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 260px;
    height: 36px;
    padding: 0 12px;
    border-radius: var(--r-pill);
    background: var(--bg-2);
    box-shadow: var(--inset);
    color: var(--muted);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    outline: none;
    user-select: text;
  }
  .search input:focus-visible {
    box-shadow: none;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: var(--s3);
  }
  .item {
    display: grid;
    gap: var(--s2);
    padding: var(--s2);
    border-radius: var(--r-md);
    background: var(--panel);
    box-shadow: inset 0 0 0 1px var(--line);
    position: relative;
  }
  .item:hover {
    background: var(--raised);
  }
  .thumb {
    position: relative;
    aspect-ratio: 16/9;
    border-radius: var(--r-sm);
    background: var(--raised-2);
    overflow: hidden;
    display: grid;
    place-items: center;
    color: var(--faint);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform var(--t-med) var(--ease);
  }
  .thumb:hover img {
    transform: scale(1.04);
  }
  .count {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(0, 0, 0, 0.75);
    font-size: var(--fs-xs);
    color: #fff;
  }
  .info {
    padding: 0 4px;
    min-width: 0;
  }
  h4 {
    margin: 0;
    font-size: var(--fs-sm);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    display: flex;
    gap: 5px;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .acts {
    position: absolute;
    top: 12px;
    right: 12px;
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--r-sm);
    background: rgba(10, 10, 11, 0.85);
    backdrop-filter: blur(8px);
    opacity: 0;
    transition: opacity var(--t-fast);
  }
  .item:hover .acts,
  .item:focus-within .acts {
    opacity: 1;
  }
</style>
