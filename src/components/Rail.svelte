<script lang="ts">
  import ChartColumn from "@lucide/svelte/icons/chart-column";
  import House from "@lucide/svelte/icons/house";
  import Layers from "@lucide/svelte/icons/layers";
  import Plus from "@lucide/svelte/icons/plus";
  import Search from "@lucide/svelte/icons/search";
  import Settings from "@lucide/svelte/icons/settings";

  import { app, go, type View } from "../lib/app.svelte";

  // An entry shows either an icon or, for the kanji grid, a glyph.
  const items: { view: View; label: string; keys: string; icon?: typeof House; glyph?: string }[] = [
    { view: "home", label: "Overview", keys: "g h", icon: House },
    { view: "decks", label: "Decks", keys: "g d", icon: Layers },
    { view: "browse", label: "Cards", keys: "/", icon: Search },
    { view: "add", label: "New card", keys: "a", icon: Plus },
    { view: "stats", label: "Statistics", keys: "g s", icon: ChartColumn },
    { view: "kanji", label: "Kanji", keys: "g k", glyph: "字" },
  ];

  // The marker slides to the current entry; it stays where it was (hidden)
  // while a view outside this group is open.
  const here = $derived(items.findIndex((item) => item.view === app.view));
  // starts on the entry of the view the app opens with
  let slot = $state(Math.max(0, items.findIndex((item) => item.view === app.view)));
  $effect(() => {
    if (here >= 0) slot = here;
  });
</script>

<nav class="rail" aria-label="Sections">
  <div class="group">
    <span class="marker" class:hidden={here < 0} style:--slot={slot}></span>
    {#each items as item (item.view)}
      {@const Icon = item.icon}
      <button
        class="item"
        class:on={app.view === item.view}
        aria-label={item.label}
        aria-current={app.view === item.view ? "page" : undefined}
        onclick={() => go(item.view)}
      >
        {#if Icon}<Icon size={18} strokeWidth={1.75} />{:else}<span class="glyph">{item.glyph}</span>{/if}
        <span class="hint">{item.label} <kbd>{item.keys}</kbd></span>
      </button>
    {/each}
  </div>
  <div class="group">
    <button
      class="item solo"
      class:on={app.view === "settings"}
      aria-label={app.update.found ? "Settings, an update is available" : "Settings"}
      onclick={() => go("settings")}
    >
      <Settings size={18} strokeWidth={1.75} />
      {#if app.update.found}<span class="dot"></span>{/if}
      <span class="hint">{app.update.found ? `Settings · kioku ${app.update.found.version} is available` : "Settings"} <kbd>g ,</kbd></span>
    </button>
  </div>
</nav>

<style>
  .rail {
    flex: none;
    width: 84px;
    padding: 28px 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
  }
  .group {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 6px;
    border-radius: var(--r-pill);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .item {
    position: relative;
    z-index: 1;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    color: var(--faint);
    transition:
      background 0.18s var(--ease),
      color 0.18s var(--ease);
  }
  .item:hover {
    color: var(--fg);
    background: var(--surface-2);
  }
  .item.on {
    color: var(--on-accent);
  }
  .item.on:hover {
    background: transparent;
  }
  .item.solo.on,
  .item.solo.on:hover {
    background: var(--accent);
  }
  /* 44 px entry + 8 px gap per step */
  .marker {
    position: absolute;
    top: 6px;
    left: 6px;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    background: var(--accent);
    translate: 0 calc(var(--slot) * 52px);
    transition:
      translate 0.46s var(--out-quint),
      opacity 0.2s var(--ease);
  }
  .marker.hidden {
    opacity: 0;
  }
  /* a newer version is waiting */
  .dot {
    position: absolute;
    top: 9px;
    right: 9px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--good);
    box-shadow: 0 0 0 2px var(--bg);
  }
  .item.solo.on .dot {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .glyph {
    font-size: 16px;
    font-weight: 400;
    line-height: 1;
  }
  .hint {
    position: absolute;
    left: calc(100% + 14px);
    top: 50%;
    transform: translateY(-50%) translateX(-4px);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 12px;
    border-radius: var(--r-pill);
    background: var(--surface-3);
    color: var(--fg);
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity 0.15s var(--ease),
      transform 0.15s var(--ease);
    z-index: 30;
  }
  .item:hover .hint {
    opacity: 1;
    transform: translateY(-50%);
    transition-delay: 0.35s;
  }
</style>
