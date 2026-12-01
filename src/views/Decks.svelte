<script lang="ts">
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Download from "@lucide/svelte/icons/download";
  import Plus from "@lucide/svelte/icons/plus";
  import { save } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";

  import { api, type DeckNode } from "../lib/api";
  import { app, attempt, dueOf, flatten, learnMoreOf, practiseOf, refresh, study, toast } from "../lib/app.svelte";
  import { fmtNum } from "../lib/format";
  import { plain, pushKeys } from "../lib/keys";

  let index = $state(0);
  let list: HTMLElement;

  const rows = $derived(flatten(app.decks));
  const current = $derived<DeckNode | undefined>(rows[Math.min(index, rows.length - 1)]);
  const totalDue = $derived(app.decks.reduce((s, d) => s + dueOf(d), 0));

  function move(step: number) {
    index = Math.max(0, Math.min(rows.length - 1, index + step));
    queueMicrotask(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }

  async function collapse(deck: DeckNode, collapsed: boolean) {
    if (deck.children.length === 0 || deck.collapsed === collapsed) return;
    deck.collapsed = collapsed;
    await attempt(() => api.setDeckCollapsed(deck.id, collapsed));
  }

  function open(deck: DeckNode) {
    if (dueOf(deck) > 0) study({ id: deck.id, name: deck.path });
    else toast("Nothing more is due in this deck today.");
  }

  function create() {
    app.overlay = {
      kind: "prompt",
      title: "New deck",
      label: "Name – separate subdecks with ::",
      value: "",
      action: "Create",
      run: async (name) => {
        await api.createDeck(name);
        await refresh();
      },
    };
  }

  function rename(deck: DeckNode) {
    app.overlay = {
      kind: "prompt",
      title: "Rename deck",
      label: "Name – use :: to put it in a folder, e.g. Japanese::Core 2000",
      value: deck.path,
      action: "Rename",
      run: async (name) => {
        await api.renameDeck(deck.id, name);
        await refresh();
      },
    };
  }

  function remove(deck: DeckNode) {
    app.overlay = {
      kind: "confirm",
      title: `Delete “${deck.name}”?`,
      text:
        deck.total > 0
          ? `The deck and its ${fmtNum(deck.total)} cards will be deleted, along with their history.`
          : "The empty deck will be deleted.",
      action: "Delete",
      danger: true,
      run: async () => {
        const removed = await api.removeDeck(deck.id);
        await refresh();
        index = Math.max(0, Math.min(index, rows.length - 1));
        toast(`Deck deleted, ${fmtNum(removed)} cards removed`);
      },
    };
  }

  async function exportDeck(deck: DeckNode) {
    const path = await save({
      title: "Export deck",
      defaultPath: `${deck.name.replace(/[\\/:*?"<>|]/g, "_")}.apkg`,
      filters: [{ name: "Anki deck", extensions: ["apkg"] }],
    });
    if (!path) return;
    const notes = await attempt(() => api.exportDeck(deck.id, path, true));
    if (notes !== undefined) toast(`${fmtNum(notes)} notes exported`);
  }

  onMount(() =>
    pushKeys((k) => {
      if (!plain(k)) return false;
      const deck = current;
      switch (k.key) {
        case "j":
        case "ArrowDown":
          move(1);
          return true;
        case "k":
        case "ArrowUp":
          move(-1);
          return true;
        case "n":
          create();
          return true;
        case "i":
          app.overlay = { kind: "import" };
          return true;
      }
      if (!deck) return false;
      switch (k.key) {
        case "Enter":
        case "Space":
          open(deck);
          return true;
        case "h":
        case "ArrowLeft":
          void collapse(deck, true);
          return true;
        case "l":
        case "ArrowRight":
          void collapse(deck, false);
          return true;
        case "f":
          practiseOf(deck);
          return true;
        case "m":
          learnMoreOf(deck);
          return true;
        case "o":
          app.overlay = { kind: "options", deckId: deck.id };
          return true;
        case "v":
          app.overlay = { kind: "reverse", deckId: deck.id };
          return true;
        case "r":
          rename(deck);
          return true;
        case "x":
          void exportDeck(deck);
          return true;
        case "Delete":
          remove(deck);
          return true;
      }
      return false;
    }),
  );
</script>

<div class="view">
  <div class="view-head">
    <div>
      <span class="label">{fmtNum(totalDue)} due · {fmtNum(app.cardCount)} cards</span>
      <h1 class="view-title">Decks</h1>
    </div>
    <div class="actions">
      <button class="pill ghost" onclick={() => (app.overlay = { kind: "import" })}>
        <Download size={16} strokeWidth={1.75} />Import <kbd>i</kbd>
      </button>
      <button class="pill" onclick={create}><Plus size={16} strokeWidth={1.75} />New deck <kbd>n</kbd></button>
    </div>
  </div>

  <div class="stage fill">
  <div class="card table">
    <div class="cols label">
      <span>Deck</span><span>New</span><span>Learn</span><span>Review</span><span>Total</span>
    </div>
    <div class="scroll" bind:this={list}>
      {#each rows as deck, i (deck.id)}
        <div
          class="row"
          class:on={i === index}
          role="button"
          tabindex="-1"
          onmousemove={() => (index = i)}
          onclick={() => open(deck)}
          onkeydown={() => {}}
        >
          <span class="name" style:padding-left="{(deck.level - 1) * 22}px">
            <button
              class="tw"
              class:open={!deck.collapsed}
              class:hidden={deck.children.length === 0}
              tabindex="-1"
              aria-label={deck.collapsed ? "Expand" : "Collapse"}
              onclick={(e) => {
                e.stopPropagation();
                void collapse(deck, !deck.collapsed);
              }}
            >
              <ChevronRight size={15} strokeWidth={1.75} />
            </button>
            <span class="text" class:top={deck.level === 1}>{deck.name}</span>
          </span>
          <span class="n num" class:zero={deck.newCount === 0} style:--c="var(--c-new)">{fmtNum(deck.newCount)}</span>
          <span class="n num" class:zero={deck.learnCount === 0} style:--c="var(--c-learn)">{fmtNum(deck.learnCount)}</span>
          <span class="n num" class:zero={deck.reviewCount === 0} style:--c="var(--c-review)">{fmtNum(deck.reviewCount)}</span>
          <span class="n num total">{fmtNum(deck.total)}</span>
        </div>
      {:else}
        <div class="empty"><p>No decks yet.</p></div>
      {/each}
    </div>
    <div class="foot faint">
      <span><kbd>↵</kbd> study</span><span><kbd>f</kbd> free practice</span><span><kbd>m</kbd> more new</span><span><kbd>o</kbd> settings</span><span><kbd>v</kbd> reverse</span><span><kbd>r</kbd> rename</span>
      <span><kbd>x</kbd> export</span><span><kbd>Del</kbd> delete</span>
    </div>
  </div>
  </div>
</div>

<style>
  .actions {
    display: flex;
    gap: 8px;
  }
  .fill {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .table {
    flex: 1;
    min-height: 0;
    padding: 10px;
    gap: 0;
  }
  .cols,
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 76px 76px 76px 84px;
    align-items: center;
    gap: 8px;
    padding: 0 16px;
  }
  .cols {
    height: 40px;
    flex: none;
  }
  .cols span:not(:first-child),
  .n {
    text-align: right;
  }
  .scroll {
    flex: 1;
  }
  .row {
    height: 48px;
    border-radius: 16px;
    cursor: pointer;
  }
  .row.on {
    background: var(--surface-2);
  }
  .name {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .tw {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 50%;
    color: var(--faint);
    transition: transform 0.18s var(--ease);
  }
  .tw:hover {
    color: var(--fg);
  }
  .tw.open {
    transform: rotate(90deg);
  }
  .tw.hidden {
    visibility: hidden;
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  .text.top {
    font-size: 15px;
    font-weight: 500;
    color: var(--fg);
  }
  .n {
    font-weight: 500;
    color: var(--c, var(--fg));
  }
  .n.zero,
  .n.total {
    color: var(--faint);
    font-weight: 400;
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    padding: 12px 16px 6px;
    font-size: 12px;
    flex: none;
  }
  .foot span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>
