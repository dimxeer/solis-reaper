<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    value = $bindable(),
    options,
    width = "180px",
    onchange,
  }: {
    value: string;
    options: { v: string; l: string; hint?: string }[];
    width?: string;
    onchange?: (v: string) => void;
  } = $props();

  let open = $state(false);
  let root: HTMLDivElement;
  let hi = $state(0);
  const current = $derived(options.find((o) => o.v === value) ?? options[0]);

  function pick(v: string) {
    value = v;
    open = false;
    onchange?.(v);
  }
  function toggle() {
    open = !open;
    hi = Math.max(0, options.findIndex((o) => o.v === value));
  }
  function key(e: KeyboardEvent) {
    if (!open && (e.key === "Enter" || e.key === " " || e.key === "ArrowDown")) {
      e.preventDefault();
      toggle();
    } else if (open) {
      if (e.key === "Escape") open = false;
      else if (e.key === "ArrowDown") hi = Math.min(options.length - 1, hi + 1);
      else if (e.key === "ArrowUp") hi = Math.max(0, hi - 1);
      else if (e.key === "Enter") pick(options[hi].v);
      else return;
      e.preventDefault();
      e.stopPropagation();
    }
  }
</script>

<svelte:window onpointerdown={(e) => open && !root.contains(e.target as Node) && (open = false)} />

<div class="sel" bind:this={root} style="width:{width}">
  <button class="trigger" class:open onclick={toggle} onkeydown={key} aria-haspopup="listbox" aria-expanded={open}>
    <span>{current?.l}</span>
    <span class="chev"><Icon name="chevron" size={15} /></span>
  </button>
  {#if open}
    <div class="menu" role="listbox">
      {#each options as o, i}
        <button
          class="item"
          class:on={o.v === value}
          class:hi={i === hi}
          role="option"
          aria-selected={o.v === value}
          onpointerenter={() => (hi = i)}
          onclick={() => pick(o.v)}
        >
          <span>{o.l}</span>
          {#if o.hint}<span class="hint">{o.hint}</span>{/if}
          {#if o.v === value}<span class="tick"><Icon name="check" size={14} /></span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sel {
    position: relative;
    flex: none;
  }
  .trigger {
    width: 100%;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 0 10px 0 14px;
    border-radius: var(--r-sm);
    background: var(--bg-2);
    box-shadow: var(--hair), inset 0 1px 0 rgba(255, 255, 255, 0.03);
    font-size: var(--fs-md);
    font-weight: 550;
    transition: box-shadow var(--t-fast), background var(--t-fast);
  }
  .trigger:hover {
    background: var(--raised);
  }
  .trigger.open {
    box-shadow: inset 0 0 0 1px var(--rose-line), 0 0 0 4px var(--rose-soft);
  }
  .chev {
    display: grid;
    color: var(--muted);
    transition: transform var(--t-med) var(--ease);
  }
  .open .chev {
    transform: rotate(180deg);
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    min-width: 100%;
    z-index: 30;
    display: grid;
    gap: 2px;
    padding: 6px;
    border-radius: var(--r-md);
    background: rgba(30, 30, 33, 0.92);
    backdrop-filter: blur(18px);
    box-shadow: var(--sh-3);
    transform-origin: top center;
    animation: drop 180ms var(--ease);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 10px;
    border-radius: var(--r-xs);
    color: var(--text-2);
    font-size: var(--fs-md);
    text-align: left;
    white-space: nowrap;
  }
  .item span:first-child {
    flex: 1;
  }
  .item.hi {
    background: rgba(255, 255, 255, 0.06);
    color: var(--text);
  }
  .item.on {
    color: var(--text);
    font-weight: 600;
  }
  .hint {
    color: var(--faint);
    font-size: var(--fs-xs);
  }
  .tick {
    display: grid;
    color: var(--rose);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
  }
</style>
