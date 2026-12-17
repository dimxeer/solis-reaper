<script lang="ts">
  import { app } from "../state.svelte";
  import { TOOLS } from "../tools";
  import Icon from "../Icon.svelte";

  const linkTools = TOOLS.filter((t) => t.input === "link");
  const fileTools = TOOLS.filter((t) => t.input === "file");
</script>

<section class="wrap">
  <header>
    <h1>Tools</h1>
    <p>Quick jobs you do every day. Start from a link, or from a file on your PC.</p>
  </header>

  <div class="group">
    <div class="gh"><Icon name="link" size={16} /><h2>From a link</h2></div>
    <div class="grid">
      {#each linkTools as t}
        <button class="tool" style="--tint:{t.tint}" onclick={() => (app.tool = { id: t.id })}>
          <span class="ico"><Icon name={t.icon} size={22} /></span>
          <span class="txt"><b>{t.title}</b><span>{t.sub}</span></span>
          <span class="go"><Icon name="arrow" size={16} /></span>
        </button>
      {/each}
    </div>
  </div>

  <div class="group">
    <div class="gh"><Icon name="file" size={16} /><h2>From a file on your PC</h2></div>
    <div class="files">
      <div class="grid">
        {#each fileTools as t}
          <button class="tool" style="--tint:{t.tint}" onclick={() => (app.tool = { id: t.id })}>
            <span class="ico"><Icon name={t.icon} size={22} /></span>
            <span class="txt"><b>{t.title}</b><span>{t.sub}</span></span>
            <span class="go"><Icon name="arrow" size={16} /></span>
          </button>
        {/each}
      </div>
      <button class="dropzone" onclick={() => (app.tool = { id: "to_mp3" })}>
        <span class="dz"><Icon name="drop" size={22} /></span>
        <b>Drop a video or song here</b>
        <span>or anywhere on the window</span>
      </button>
    </div>
  </div>
</section>

<style>
  .wrap {
    max-width: 980px;
    margin: 0 auto;
    padding: var(--s8) var(--s8) var(--s10);
    display: grid;
    gap: var(--s8);
  }
  h1 {
    margin: 0;
    font-size: var(--fs-3xl);
    font-weight: 500;
    letter-spacing: -0.035em;
  }
  header p {
    margin: 8px 0 0;
    color: var(--muted);
  }
  .group {
    display: grid;
    gap: var(--s3);
  }
  .gh {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-md);
    font-weight: 600;
    color: var(--text-2);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: var(--s3);
  }
  .files {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: var(--s3);
  }
  .files .grid {
    grid-template-columns: 1fr;
  }
  .tool {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s4);
    min-height: 84px;
    padding: var(--s4) var(--s5);
    border-radius: var(--r-lg);
    background: var(--panel);
    box-shadow: var(--hair), var(--card-edge);
    text-align: left;
    transition: transform var(--t-med) var(--ease), box-shadow var(--t-med), background var(--t-med);
  }
  .tool:hover {
    transform: translateY(-2px);
    background: radial-gradient(120% 140% at 0% 50%, color-mix(in srgb, var(--tint) 16%, transparent), transparent 60%), var(--raised);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--tint) 35%, transparent), 0 18px 36px -20px color-mix(in srgb, var(--tint) 45%, transparent);
  }
  .ico {
    width: 48px;
    height: 48px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 16px;
    color: var(--tint);
    background: color-mix(in srgb, var(--tint) 13%, transparent);
  }
  .txt {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .txt b {
    font-weight: 600;
  }
  .txt span {
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .go {
    width: 34px;
    height: 34px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: var(--raised-2);
    color: var(--muted);
    transition: background var(--t-fast), color var(--t-fast), transform var(--t-med) var(--spring);
  }
  .tool:hover .go {
    background: #ececf0;
    color: #0b0b0d;
    transform: rotate(45deg);
  }
  .dropzone {
    display: grid;
    place-items: center;
    align-content: center;
    gap: 6px;
    padding: var(--s6);
    border-radius: var(--r-lg);
    background: repeating-linear-gradient(135deg, transparent 0 10px, rgba(255, 255, 255, 0.015) 10px 20px), var(--bg-2);
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    color: var(--muted);
    font-size: var(--fs-sm);
    text-align: center;
    transition: box-shadow var(--t-med), color var(--t-med);
  }
  .dropzone:hover {
    box-shadow: inset 0 0 0 1.5px var(--rose-line);
    color: var(--text-2);
  }
  .dropzone b {
    color: var(--text);
    font-weight: 600;
  }
  .dz {
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    margin-bottom: 6px;
    border-radius: 18px;
    background: var(--rose-soft);
    color: var(--rose-hi);
  }
</style>
