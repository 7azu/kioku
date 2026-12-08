<script lang="ts">
  import { onMount } from "svelte";

  import {
    app,
    canLearnMore,
    checkUpdate,
    dueOf,
    flatten,
    go,
    learnMore,
    practise,
    saveSettings,
    study,
    subtreeIds,
    syncNow,
  } from "../lib/app.svelte";
  import { fmtNum } from "../lib/format";
  import Modal from "./Modal.svelte";

  type Item = { label: string; hint: string; run: () => void };

  let query = $state("");
  let index = $state(0);
  let input: HTMLInputElement;
  let list: HTMLElement;

  const close = () => (app.overlay = null);

  const items = $derived.by<Item[]>(() => {
    const out: Item[] = [
      { label: "Overview", hint: "g h", run: () => go("home") },
      { label: "Decks", hint: "g d", run: () => go("decks") },
      { label: "Browse cards", hint: "/", run: () => go("browse") },
      { label: "New card", hint: "a", run: () => go("add") },
      { label: "Statistics", hint: "g s", run: () => go("stats") },
      { label: "Kanji", hint: "g k", run: () => go("kanji") },
      { label: "Settings", hint: "g ,", run: () => go("settings") },
      { label: "Import cards", hint: "", run: () => (app.overlay = { kind: "import" }) },
      { label: "Sync", hint: "Ctrl S", run: () => void syncNow() },
      {
        label: "Check for updates",
        hint: "",
        run: () => {
          go("settings");
          void checkUpdate();
        },
      },
      { label: "Show keyboard shortcuts", hint: "?", run: () => (app.overlay = { kind: "help" }) },
      {
        label:
          (app.settings.cardColors ?? "theme") === "theme"
            ? "Show cards in deck colours"
            : "Show cards in app colours",
        hint: "",
        run: () => {
          void saveSettings({ cardColors: (app.settings.cardColors ?? "theme") === "theme" ? "deck" : "theme" });
          close();
        },
      },
    ];
    for (const d of flatten(app.decks, true)) {
      const due = dueOf(d);
      out.push({
        label: `Study: ${d.path.replaceAll("::", " › ")}`,
        hint: due > 0 ? `${fmtNum(due)} due` : "done",
        run: () => study({ id: d.id, name: d.path }),
      });
    }
    for (const d of flatten(app.decks, true).filter(canLearnMore)) {
      out.push({
        label: `More new cards: ${d.path.replaceAll("::", " › ")}`,
        hint: "today",
        run: () => void learnMore([{ id: d.id, name: d.path }]),
      });
    }
    out.push({ label: "Free practice: all decks", hint: "not rated", run: () => void practise(null, null) });
    for (const d of flatten(app.decks, true)) {
      out.push({
        label: `Free practice: ${d.path.replaceAll("::", " › ")}`,
        hint: "not rated",
        run: () => void practise({ id: d.id, name: d.path }, subtreeIds(d)),
      });
    }
    return out;
  });

  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (words.length === 0) return items;
    return items.filter((i) => {
      const text = i.label.toLowerCase();
      return words.every((w) => text.includes(w));
    });
  });

  $effect(() => {
    void query;
    index = 0;
  });

  function move(step: number) {
    if (shown.length === 0) return;
    index = (index + step + shown.length) % shown.length;
    queueMicrotask(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }

  function run(item: Item | undefined) {
    if (!item) return;
    close();
    item.run();
  }

  onMount(() => input.focus());
</script>

<Modal
  onclose={close}
  width={600}
  top
  onkey={(k) => {
    if (k.key === "ArrowDown" || (k.ctrl && (k.key === "j" || k.key === "n"))) return (move(1), true);
    if (k.key === "ArrowUp" || (k.ctrl && (k.key === "k" || k.key === "p"))) return (move(-1), true);
    if (k.key === "Enter") return (run(shown[index]), true);
    return false;
  }}
>
  <input class="q" bind:this={input} bind:value={query} placeholder="Command or deck …" spellcheck="false" />
  <div class="list scroll" bind:this={list}>
    {#each shown as item, i (item.label)}
      <button class="item" class:on={i === index} onmousemove={() => (index = i)} onclick={() => run(item)}>
        <span>{item.label}</span>
        {#if item.hint}<span class="hint">{item.hint}</span>{/if}
      </button>
    {:else}
      <p class="none muted">Nothing found.</p>
    {/each}
  </div>
</Modal>

<style>
  .q {
    height: 60px;
    padding: 0 24px;
    border: 0;
    border-bottom: 1px solid var(--line);
    background: transparent;
    font-size: 17px;
    user-select: text;
  }
  .q::placeholder {
    color: var(--faint);
  }
  .list {
    padding: 8px;
    max-height: 46vh;
  }
  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
    height: 40px;
    padding: 0 16px;
    border-radius: 14px;
    text-align: left;
    color: var(--muted);
  }
  .item span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item.on {
    background: var(--surface-2);
    color: var(--fg);
  }
  .hint {
    flex: none;
    font-family: var(--mono);
    font-size: 11px;
    letter-spacing: 0.04em;
    color: var(--faint);
  }
  .none {
    padding: 18px 16px;
  }
</style>
