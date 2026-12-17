<script lang="ts">
  import { api } from "../api";
  import { app, guard, saveSettings, toast } from "../state.svelte";
  import Icon from "../Icon.svelte";
  import Select from "../Select.svelte";

  const s = $derived(app.settings!);
  let updating = $state(false);
  
  function set<K extends keyof NonNullable<typeof app.settings>>(k: K, v: NonNullable<typeof app.settings>[K]) {
    if (!app.settings) return;
    app.settings[k] = v;
    saveSettings();
  }

  async function chooseFolder() {
    const p = await guard(api.pickFolder());
    if (p) set("save_dir", p);
  }
  async function update() {
    updating = true;
    const r = await guard(api.updateEngines());
    updating = false;
    if (r) toast("Site support is up to date", "ok");
  }
  async function disconnect(id: string) {
    const r = await guard(api.disconnect(id));
    if (r) app.accounts = r;
  }

</script>

{#if s}
  <section class="wrap">
    <h1>Settings</h1>

    {#if app.accounts.some((a) => a.connected)}
      <div class="group card">
        <h2>Signed in</h2>
        {#each app.accounts.filter((a) => a.connected) as a}
          <div class="row">
            <div class="txt"><b>{a.name}</b><span>Used only for downloads that need it</span></div>
            <button class="btn sm ghost" onclick={() => disconnect(a.id)}>Sign out</button>
          </div>
        {/each}
      </div>
    {/if}

    <div class="group card">
      <h2>Saving</h2>
      <div class="row">
        <div class="txt"><b>Download folder</b><span class="mono path selectable">{s.save_dir}</span></div>
        <div class="ctl"><button class="btn sm ghost" onclick={() => guard(api.reveal(s.save_dir))}>Open</button><button class="btn sm" onclick={chooseFolder}>Change</button></div>
      </div>
      <div class="row">
        <div class="txt">
          <b>Sort into folders by site and creator</b>
          <span>Like <span class="mono">Instagram\natgeo\</span>. Files never mix or overwrite each other.</span>
        </div>
        <button class="switch" class:on={s.organize} onclick={() => set("organize", !s.organize)} aria-label="Organize"></button>
      </div>
    </div>

    <div class="group card">
      <h2>Quality</h2>
      <div class="row">
        <div class="txt"><b>Video quality</b><span>Used for quick downloads. You can still pick per video.</span></div>
        <Select
          value={s.video_quality}
          width="190px"
          onchange={(v) => set("video_quality", v)}
          options={[
            { v: "best", l: "Best available" },
            { v: "2160", l: "4K", hint: "2160p" },
            { v: "1440", l: "2K", hint: "1440p" },
            { v: "1080", l: "1080p", hint: "Full HD" },
            { v: "720", l: "720p", hint: "HD" },
            { v: "480", l: "480p" },
          ]}
        />
      </div>
      <div class="row">
        <div class="txt"><b>Video type</b></div>
        <div class="seg">
          {#each ["mp4", "mkv", "webm"] as f}<button class:on={s.video_container === f} onclick={() => set("video_container", f)}>{f.toUpperCase()}</button>{/each}
        </div>
      </div>
      <div class="row">
        <div class="txt"><b>Plays everywhere</b><span>Videos open in Windows, Premiere, phones and WhatsApp. Turn off for smaller files.</span></div>
        <button class="switch" class:on={s.compat_h264} onclick={() => set("compat_h264", !s.compat_h264)} aria-label="Plays everywhere"></button>
      </div>
      <div class="row">
        <div class="txt"><b>Music type</b><span>Cover art and song names are added for you.</span></div>
        <div class="seg">
          {#each ["mp3", "m4a", "opus", "flac"] as f}<button class:on={s.audio_format === f} onclick={() => set("audio_format", f)}>{f.toUpperCase()}</button>{/each}
        </div>
      </div>
      <div class="row">
        <div class="txt"><b>Add subtitles to videos</b><span>English, Sinhala and Tamil, when available.</span></div>
        <button class="switch" class:on={s.embed_subs} onclick={() => set("embed_subs", !s.embed_subs)} aria-label="Subtitles"></button>
      </div>
    </div>

    <div class="group card">
      <h2>Speed</h2>
      <div class="row">
        <div class="txt"><b>Downloads at once</b><span>The rest wait their turn.</span></div>
        <div class="seg">
          {#each [1, 2, 3, 4, 6] as n}<button class:on={s.concurrency === n} onclick={() => set("concurrency", n)}>{n}</button>{/each}
        </div>
      </div>
      <div class="row">
        <div class="txt"><b>Turbo</b><span>Faster on good internet. Some sites may slow you down.</span></div>
        <button class="switch" class:on={s.turbo} onclick={() => set("turbo", !s.turbo)} aria-label="Turbo"></button>
      </div>
    </div>

    <div class="group card">
      <h2>App</h2>
      <div class="row">
        <div class="txt"><b>Keep running in the tray</b><span>Closing the window keeps downloads going.</span></div>
        <button class="switch" class:on={s.close_to_tray} onclick={() => set("close_to_tray", !s.close_to_tray)} aria-label="Tray"></button>
      </div>
      <div class="row">
        <div class="txt"><b>Notify when done</b></div>
        <button class="switch" class:on={s.notify} onclick={() => set("notify", !s.notify)} aria-label="Notify"></button>
      </div>
      <div class="row">
        <div class="txt"><b>Offer copied links</b><span>Copy a link anywhere, come back, and it's ready to download.</span></div>
        <button class="switch" class:on={s.watch_clipboard} onclick={() => set("watch_clipboard", !s.watch_clipboard)} aria-label="Clipboard"></button>
      </div>
      <div class="row">
        <div class="txt"><b>A site stopped working?</b><span>Sites change often. This fetches the latest fixes.</span></div>
        <button class="btn sm" onclick={update} disabled={updating}>
          {#if updating}<span class="spin"><Icon name="loader" size={14} /></span>Checking…{:else}<Icon name="retry" size={14} />Get fixes{/if}
        </button>
      </div>
    </div>

    <p class="foot">Solis Reaper v{app.version} · made by <b>dimxeer</b> · open source (MIT)</p>
  </section>
{/if}

<style>
  .wrap {
    max-width: 760px;
    margin: 0 auto;
    padding: var(--s8) var(--s8) var(--s10);
    display: grid;
    gap: var(--s4);
  }
  h1 {
    margin: 0 0 var(--s2);
    font-size: var(--fs-3xl);
    font-weight: 500;
    letter-spacing: -0.035em;
  }
  .group {
    padding: var(--s3) var(--s6) var(--s2);
  }
  h2 {
    margin: var(--s3) 0 var(--s1);
    font-size: var(--fs-lg);
    font-weight: 550;
    letter-spacing: -0.01em;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s5);
    padding: 14px 0;
    border-top: 1px solid var(--line);
  }
  h2 + .row {
    border-top: 0;
  }
  .txt {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .txt b {
    font-weight: 560;
  }
  .txt span {
    color: var(--muted);
    font-size: var(--fs-sm);
  }
  .path {
    font-size: var(--fs-xs) !important;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ctl {
    display: flex;
    gap: var(--s2);
    flex: none;
  }
  .foot {
    margin: var(--s4) 0 0;
    text-align: center;
    color: var(--faint);
    font-size: var(--fs-xs);
  }
</style>
