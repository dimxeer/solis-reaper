<script lang="ts">
  import { api } from "../api";
  import { app, guard } from "../state.svelte";
  import Icon from "../Icon.svelte";
  import JobCard from "../JobCard.svelte";

  type Filter = "all" | "active" | "done" | "failed";
  let filter = $state<Filter>("all");

  const sorted = $derived([...app.jobs].sort((a, b) => b.created - a.created));
  const counts = $derived({
    all: app.jobs.length,
    active: app.jobs.filter((j) => j.status === "running" || j.status === "queued").length,
    done: app.jobs.filter((j) => j.status === "done").length,
    failed: app.jobs.filter((j) => j.status === "error" || j.status === "canceled").length,
  });
  const shown = $derived(
    sorted.filter((j) =>
      filter === "all"
        ? true
        : filter === "active"
          ? j.status === "running" || j.status === "queued"
          : filter === "done"
            ? j.status === "done"
            : j.status === "error" || j.status === "canceled",
    ),
  );
  const failed = $derived(app.jobs.filter((j) => j.status === "error"));
</script>

<section class="wrap">
  <header>
    <div>
      <h1>Downloads</h1>
      <p>{counts.active ? `${counts.active} in progress · up to ${app.settings?.concurrency ?? 3} at a time` : "Nothing running right now"}</p>
    </div>
    <div class="tools">
      {#if failed.length}
        <button class="btn sm" onclick={() => failed.forEach((j) => api.retry(j.id))}><Icon name="retry" size={14} />Retry failed</button>
      {/if}
      <button class="btn sm" onclick={() => guard(api.reveal(app.settings?.save_dir ?? ""))}><Icon name="folder" size={14} />Open folder</button>
      <button class="btn sm ghost" disabled={counts.done + counts.failed === 0} onclick={() => guard(api.clearFinished())}>Clear finished</button>
    </div>
  </header>

  <div class="seg">
    {#each [["all", "All"], ["active", "Active"], ["done", "Completed"], ["failed", "Failed"]] as [k, l]}
      <button class:on={filter === k} onclick={() => (filter = k as Filter)}>{l}<span class="n">{counts[k as Filter]}</span></button>
    {/each}
  </div>

  {#if shown.length}
    <div class="list">
      {#each shown as j (j.id)}<JobCard job={j} />{/each}
    </div>
  {:else}
    <div class="empty card">
      <Icon name="queue" size={34} stroke={1.4} />
      <h3>{filter === "all" ? "No downloads yet" : "Nothing here"}</h3>
      <p>Paste a link on the Download page and it shows up here with live progress.</p>
      <button class="btn primary lit-liquid" onclick={() => (app.view = "download")}><Icon name="download" size={16} />New download</button>
    </div>
  {/if}
</section>

<style>
  .wrap {
    max-width: 980px;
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
    gap: var(--s2);
  }
  .seg {
    justify-self: start;
  }
  .n {
    margin-left: 4px;
    padding: 0 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    font-size: 10.5px;
  }
  .list {
    display: grid;
    gap: var(--s2);
  }
</style>
