<script lang="ts">
  // Choose which subdecks of a folder take part: in free practice, or in
  // another round of new cards.
  import Check from "@lucide/svelte/icons/check";
  import Minus from "@lucide/svelte/icons/minus";
  import { untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";

  import type { DeckNode } from "../lib/api";
  import { app, canLearnMore, findDeck, flatten, learnMore, practise, saveSettings } from "../lib/app.svelte";
  import { fmtNum } from "../lib/format";
  import Modal from "./Modal.svelte";

  let props: { mode: "practice" | "more"; deckId: number } = $props();
  // The sheet is opened for one purpose and one deck, and shows the decks as
  // they are at that moment.
  const { mode, deckId } = untrack(() => ({ mode: props.mode, deckId: props.deckId }));
  const root = findDeck(deckId);
  const rows = root ? flatten(root.children, true) : [];
  const key = `${mode}:${deckId}`;

  /** What a deck has to offer: cards studied before, or new cards waiting. */
  const worth = (d: DeckNode) => (mode === "practice" ? d.total - d.newWaiting : d.newWaiting);
  /** The decks without subdecks below a deck that have something to offer; only these are picked. */
  const leaves = (d: DeckNode): DeckNode[] =>
    d.children.length === 0 ? (worth(d) > 0 ? [d] : []) : d.children.flatMap(leaves);
  const all = root ? leaves(root) : [];

  function initial(): number[] {
    const known = new Set(all.map((d) => d.id));
    const saved = (app.settings.picks?.[key] ?? []).filter((id) => known.has(id));
    if (saved.length > 0) return saved;
    // more new cards: by default from the decks that are done for today
    const done = mode === "more" ? all.filter(canLearnMore) : [];
    return (done.length > 0 ? done : all).map((d) => d.id);
  }

  const picked = new SvelteSet<number>(initial());
  let index = $state(0);
  let list: HTMLElement;

  const close = () => (app.overlay = null);

  function mark(d: DeckNode): "all" | "some" | "none" | "empty" {
    const below = leaves(d);
    if (below.length === 0) return "empty";
    const n = below.filter((e) => picked.has(e.id)).length;
    return n === below.length ? "all" : n > 0 ? "some" : "none";
  }

  function toggle(d: DeckNode | undefined) {
    if (!d) return;
    const on = mark(d) !== "all";
    for (const e of leaves(d)) on ? picked.add(e.id) : picked.delete(e.id);
  }

  /** Pick this deck and nothing else. */
  function only(d: DeckNode | undefined) {
    if (!d || leaves(d).length === 0) return;
    picked.clear();
    for (const e of leaves(d)) picked.add(e.id);
  }

  function toggleAll() {
    const on = picked.size < all.length;
    for (const e of all) on ? picked.add(e.id) : picked.delete(e.id);
  }

  function move(step: number) {
    if (rows.length === 0) return;
    index = Math.max(0, Math.min(rows.length - 1, index + step));
    queueMicrotask(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }

  function confirm() {
    if (!root || picked.size === 0) return;
    // remember a choice that is not simply everything
    const picks = { ...(app.settings.picks ?? {}) };
    if (picked.size === all.length) delete picks[key];
    else picks[key] = [...picked];
    void saveSettings({ picks });

    const whole = (d: DeckNode) => mark(d) === "all";
    const from = { id: root.id, name: root.path };
    close();
    if (mode === "practice") {
      // the picked decks, and folders picked as a whole for cards lying in them directly
      void practise(from, [root, ...rows].filter(whole).map((d) => d.id));
    } else {
      // the topmost decks picked as a whole; each starts its day's new cards over
      const tops: DeckNode[] = [];
      const walk = (d: DeckNode) => (whole(d) ? tops.push(d) : d.children.forEach(walk));
      walk(root);
      void learnMore(
        tops.map((d) => ({ id: d.id, name: d.path })),
        from,
      );
    }
  }
</script>

<Modal
  onclose={close}
  width={560}
  onkey={(k) => {
    if (k.ctrl || k.alt) return false;
    switch (k.key) {
      case "j":
      case "ArrowDown":
        return (move(1), true);
      case "k":
      case "ArrowUp":
        return (move(-1), true);
      case "Space":
        return (toggle(rows[index]), true);
      case "o":
        return (only(rows[index]), true);
      case "a":
        return (toggleAll(), true);
      case "Enter":
        return (confirm(), true);
    }
    return false;
  }}
>
  <div class="head">
    <span class="label">{root?.path.replaceAll("::", " › ")}</span>
    <h2 class="title">{mode === "practice" ? "Free practice" : "More new cards"}</h2>
  </div>
  <div class="list scroll" bind:this={list}>
    {#each rows as d, i (d.id)}
      {@const s = mark(d)}
      <button
        class="item"
        class:on={i === index}
        class:empty={s === "empty"}
        style:padding-left="{14 + (d.level - (root?.level ?? 0) - 1) * 22}px"
        onmousemove={() => (index = i)}
        onclick={() => toggle(d)}
      >
        <span class="box" class:checked={s === "all" || s === "some"}>
          {#if s === "all"}<Check size={13} strokeWidth={2.5} />{:else if s === "some"}<Minus size={13} strokeWidth={2.5} />{/if}
        </span>
        <span class="name" class:folder={d.children.length > 0}>{d.name}</span>
        <span class="worth num">{fmtNum(Math.max(0, worth(d)))} {mode === "practice" ? "studied" : "new"}</span>
      </button>
    {/each}
  </div>
  <div class="foot">
    <span class="keys faint"><kbd>␣</kbd> pick <kbd>o</kbd> only <kbd>a</kbd> all</span>
    <button class="pill ghost" onclick={close}>Cancel <kbd>Esc</kbd></button>
    <button class="pill primary" disabled={picked.size === 0} onclick={confirm}>Start <kbd>↵</kbd></button>
  </div>
</Modal>

<style>
  .head {
    padding: 24px 26px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title {
    font-size: 18px;
  }
  /* as tall as its decks, up to what the sheet may take of the window */
  .list {
    flex: 0 1 auto;
    min-height: 0;
    padding: 0 12px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 40px;
    padding: 0 14px;
    border-radius: 14px;
    text-align: left;
  }
  .item.on {
    background: var(--surface-2);
  }
  .item.empty {
    opacity: 0.4;
  }
  .box {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    flex: none;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1.5px var(--faint);
    color: var(--on-accent);
  }
  .box.checked {
    background: var(--accent);
    box-shadow: none;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  .name.folder,
  .item.on .name {
    color: var(--fg);
  }
  .name.folder {
    font-weight: 500;
  }
  .worth {
    flex: none;
    font-size: 12.5px;
    color: var(--faint);
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px 26px 22px;
  }
  .keys {
    margin-right: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    white-space: nowrap;
  }
  .keys kbd:not(:first-child) {
    margin-left: 8px;
  }
</style>
