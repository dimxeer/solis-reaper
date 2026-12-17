<script lang="ts">
  import { api, type Job } from "./api";
  import { guard, signInThen } from "./state.svelte";
  import Icon from "./Icon.svelte";

  let { job }: { job: Job } = $props();

  const running = $derived(job.status === "running");
  const tone = $derived(job.status === "done" ? "ok" : job.status === "error" ? "err" : "");
  const kindIcon = $derived(job.kind === "audio" ? "audio" : job.kind === "image" ? "image" : "video");
  const statusText = $derived(
    {
      queued: "Queued",
      running: job.progress > 0 ? `${Math.floor(job.progress)}%` : "Starting",
      done: "Done",
      error: "Failed",
      canceled: "Canceled",
    }[job.status],
  );
  let imgOk = $state(true);
</script>

<article class="job {job.status}">
  <div class="thumb">
    {#if job.thumbnail && imgOk}
      <img src={job.thumbnail} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => (imgOk = false)} />
    {:else}
      <Icon name={kindIcon} size={22} />
    {/if}
  </div>

  <div class="body">
    <div class="top">
      <h4 title={job.title}>{job.title}</h4>
      <span class="chip {tone === 'ok' ? 'ok' : tone === 'err' ? 'err' : running ? 'pink' : ''}">{statusText}</span>
    </div>
    <div class="bar {tone} {running ? (job.progress < 1 ? 'wait' : 'busy') : ''}">
      <i style="width:{job.status === 'done' ? 100 : Math.max(job.progress, running ? 2 : 0)}%"></i>
    </div>
    <div class="meta">
      <span class="site"><Icon name={kindIcon} size={13} />{job.site}{job.tool ? ` · ${({ clip: "Clip", thumbnail: "Thumbnail", subtitles: "Subtitles", to_mp3: "To MP3", to_mp4: "To MP4", compress: "Shrink" } as Record<string, string>)[job.tool] ?? ""}` : ""}</span>
      <span class="msg" class:err={job.status === "error"} title={job.message}>{job.message}</span>
      {#if running && (job.speed || job.eta)}
        <span class="mono stat">{job.speed}{job.eta ? ` · ${job.eta}` : ""}</span>
      {/if}
    </div>
  </div>

  <div class="actions">
    {#if job.status === "running" || job.status === "queued"}
      <button class="btn icon ghost" title="Cancel" onclick={() => guard(api.cancel(job.id))}><Icon name="x" /></button>
    {:else}
      {#if job.status === "done" && job.output}
        {#if job.files === 1}
          <button class="btn icon ghost" title="Open file" onclick={() => guard(api.openFile(job.output))}><Icon name="open" /></button>
        {/if}
        <button class="btn icon ghost" title="Show in folder" onclick={() => guard(api.reveal(job.output))}><Icon name="folder" /></button>
      {/if}
      {#if job.status === "error" && job.error.includes("signed in")}
        <button class="btn sm" onclick={() => signInThen(job.url, () => guard(api.retry(job.id)))}>Sign in &amp; retry</button>
      {/if}
      {#if job.status === "error" || job.status === "canceled"}
        <button class="btn icon ghost" title="Retry" onclick={() => guard(api.retry(job.id))}><Icon name="retry" /></button>
      {/if}
      <button class="btn icon ghost" title="Remove from list" onclick={() => guard(api.remove(job.id))}><Icon name="trash" /></button>
    {/if}
  </div>
</article>

<style>
  .job {
    display: grid;
    grid-template-columns: 96px 1fr auto;
    gap: var(--s4);
    align-items: center;
    padding: var(--s3);
    border-radius: var(--r-md);
    background: var(--panel);
    box-shadow: inset 0 0 0 1px var(--line);
    transition: background var(--t-fast);
  }
  .job:hover {
    background: var(--raised);
  }
  .thumb {
    width: 96px;
    height: 58px;
    border-radius: var(--r-sm);
    background: var(--raised-2);
    display: grid;
    place-items: center;
    color: var(--faint);
    overflow: hidden;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .body {
    min-width: 0;
    display: grid;
    gap: 7px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
  }
  h4 {
    flex: 1;
    margin: 0;
    font-size: var(--fs-md);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
    font-size: var(--fs-xs);
    color: var(--muted);
  }
  .site {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
    color: var(--text-2);
  }
  .msg {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .msg.err {
    color: var(--err);
  }
  .stat {
    white-space: nowrap;
    color: var(--text-2);
  }
  .actions {
    display: flex;
    gap: 2px;
  }
  .job.canceled {
    opacity: 0.6;
  }
</style>
