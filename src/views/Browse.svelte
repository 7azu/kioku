<script lang="ts">
  // The cards, deck by deck: boxes for the decks, a click opens one and lists
  // its cards. The search box searches the deck that is open; on the top
  // level, all of them.
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Search from "@lucide/svelte/icons/search";
  import { onMount } from "svelte";
  import { SvelteMap } from "svelte/reactivity";

  import CardFrame from "../components/CardFrame.svelte";
  import { api, type BrowseRow, type CardInfo, type CardPreview, type DeckNode } from "../lib/api";
  import { app, attempt, playFiles, refresh, subtreeIds, toast } from "../lib/app.svelte";
  import { errorText, fmtInterval, fmtNum, fmtPercent, fmtTimestamp } from "../lib/format";
  import { pushKeys } from "../lib/keys";
  import { lift } from "../lib/lift";

  const ROW = 46;
  const FLAG_COLORS = ["", "var(--again)", "var(--hard)", "var(--good)", "var(--easy)"];

  let query = $state(app.browseQuery);
  /** The open deck; null = the top level with all decks. A search handed over from elsewhere starts there. */
  let deckId = $state<number | null>(app.browseQuery ? null : app.browse.deck);
  /** List the cards of a folder although nothing is searched ("Alle Karten"). */
  let listing = $state(app.browseQuery ? false : app.browse.listing);

  function pathTo(nodes: DeckNode[], id: number): DeckNode[] | null {
    for (const d of nodes) {
      if (d.id === id) return [d];
      const below = pathTo(d.children, id);
      if (below) return [d, ...below];
    }
    return null;
  }
  /** The decks from the top down to the open one. */
  const trail = $derived(deckId === null ? [] : (pathTo(app.decks, deckId) ?? []));
  const node = $derived<DeckNode | null>(trail.at(-1) ?? null);
  /** Cards are listed when something is searched, or the open deck has no subdecks to show instead. */
  const showCards = $derived(query.trim() !== "" || listing || (node !== null && node.children.length === 0));

  /** The search as the core gets it: what was typed, within the open deck and its subdecks. */
  const scoped = $derived.by(() => {
    const typed = query.trim();
    const scope = node ? `did:${subtreeIds(node).join(",")}` : "";
    return typed && scope ? `${scope} (${typed})` : scope || typed;
  });

  type Tile = { key: string; deck: DeckNode | null; head: boolean };
  type Group = { head: DeckNode | null; decks: DeckNode[] };
  /** The decks of the open level. A folder among them shows as a heading with its own decks below. */
  const groups = $derived.by<Group[]>(() => {
    const level = node ? node.children : app.decks;
    const out: Group[] = [{ head: null, decks: level.filter((d) => d.children.length === 0) }];
    for (const d of level) if (d.children.length > 0) out.push({ head: d, decks: d.children });
    return out;
  });
  /** Everything that can be opened, in reading order; `deck: null` is "Alle Karten". */
  const tiles = $derived.by<Tile[]>(() => {
    const out: Tile[] = [{ key: "all", deck: null, head: false }];
    for (const g of groups) {
      if (g.head) out.push({ key: `h${g.head.id}`, deck: g.head, head: true });
      for (const d of g.decks) out.push({ key: `d${d.id}`, deck: d, head: false });
    }
    return out;
  });
  let tile = $state(0);
  let grid = $state<HTMLElement>();
  const tileAt = (key: string) => tiles.findIndex((t) => t.key === key);

  // The pointer picks a box only when it really moves: boxes that appear
  // under a resting pointer must not take the selection from the keyboard.
  let pointer = "";
  function hover(e: MouseEvent, at: number) {
    const now = `${e.screenX} ${e.screenY}`;
    if (pointer !== "" && now !== pointer) tile = at;
    pointer = now;
  }

  function enter(id: number | null) {
    deckId = id;
    listing = false;
    query = "";
    tile = 0;
  }

  function open(t: Tile | undefined) {
    if (!t) return;
    if (t.deck) enter(t.deck.id);
    else listing = true;
  }

  /** One step back: out of the search, out of the list of a folder, then up a deck. */
  function up(): boolean {
    if (query.trim() !== "") query = "";
    else if (listing && node && node.children.length > 0) listing = false;
    else if (listing && !node) listing = false;
    else if (node) {
      const from = node.id;
      enter(trail.at(-2)?.id ?? null);
      // land on the deck that was open
      queueMicrotask(() => (tile = Math.max(0, tiles.findIndex((t) => t.deck?.id === from))));
    } else return false;
    return true;
  }

  /** Move among the boxes: sideways in reading order, up and down to the nearest box in that direction. */
  function moveTile(dx: number, dy: number) {
    if (dx !== 0) tile = Math.max(0, Math.min(tiles.length - 1, tile + dx));
    else {
      const els = [...(grid?.querySelectorAll<HTMLElement>("[data-tile]") ?? [])];
      const from = els[tile]?.getBoundingClientRect();
      if (!from) return;
      let best = -1;
      let bestScore = Infinity;
      els.forEach((el, i) => {
        const to = el.getBoundingClientRect();
        const along = (to.top - from.top) * dy;
        if (i === tile || along < 4) return;
        const score = along + Math.abs(to.left - from.left) * 3;
        if (score < bestScore) [best, bestScore] = [i, score];
      });
      if (best >= 0) tile = best;
    }
    queueMicrotask(() => grid?.querySelector(".sel")?.scrollIntoView({ block: "nearest" }));
  }

  // Coming back to this view opens the deck that was open.
  $effect(() => {
    app.browse = { deck: node?.id ?? null, listing };
  });

  const learnedShare = (d: DeckNode) => (d.total > 0 ? (d.total - d.newWaiting) / d.total : 0);
  let ids = $state<number[]>([]);
  const rows = new SvelteMap<number, BrowseRow>();
  let index = $state(0);
  let error = $state("");
  let searching = $state(false);

  let scroller = $state<HTMLElement>();
  let input: HTMLInputElement;
  let scrollTop = $state(0);
  let height = $state(600);

  let preview = $state<CardPreview | null>(null);
  let info = $state<CardInfo | null>(null);
  let side = $state<"question" | "answer">("question");

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 6));
  const last = $derived(Math.min(ids.length, Math.ceil((scrollTop + height) / ROW) + 6));
  const visible = $derived(ids.slice(first, last));
  const currentId = $derived<number | undefined>(ids[index]);
  const currentRow = $derived(currentId !== undefined ? rows.get(currentId) : undefined);

  let searchRun = 0;
  async function search(keepIndex = false) {
    const run = ++searchRun;
    searching = true;
    try {
      const found = await api.searchCards(scoped);
      if (run !== searchRun) return;
      ids = found;
      rows.clear();
      error = "";
      index = keepIndex ? Math.max(0, Math.min(index, found.length - 1)) : 0;
      if (!keepIndex && scroller) scroller.scrollTop = 0;
    } catch (err) {
      if (run === searchRun) error = errorText(err);
    }
    if (run === searchRun) searching = false;
  }

  // Search a moment after typing stops, and at once when a deck is opened.
  let typedBefore = app.browseQuery;
  $effect(() => {
    void scoped;
    if (!showCards) {
      searchRun++;
      ids = [];
      rows.clear();
      error = "";
      return;
    }
    const typing = query !== typedBefore;
    typedBefore = query;
    const timer = setTimeout(() => void search(), typing ? 180 : 0);
    return () => clearTimeout(timer);
  });

  // Fetch the rows that scrolled into view.
  const loading = new Set<number>();
  $effect(() => {
    const missing = visible.filter((id) => !rows.has(id) && !loading.has(id));
    if (missing.length === 0) return;
    missing.forEach((id) => loading.add(id));
    void api
      .browserRows(missing)
      .then((list) => list.forEach((r) => rows.set(r.cardId, r)))
      .catch(() => {})
      .finally(() => missing.forEach((id) => loading.delete(id)));
  });

  // Load the preview for the selected card.
  $effect(() => {
    const id = currentId;
    side = "question";
    if (id === undefined) {
      preview = null;
      info = null;
      return;
    }
    const timer = setTimeout(async () => {
      const [p, i] = await Promise.all([api.previewCard(id).catch(() => null), api.cardInfo(id).catch(() => null)]);
      if (id === ids[index]) {
        preview = p;
        info = i;
      }
    }, 70);
    return () => clearTimeout(timer);
  });

  function move(step: number) {
    if (ids.length === 0 || !scroller) return;
    index = Math.max(0, Math.min(ids.length - 1, index + step));
    const top = index * ROW;
    if (top < scroller.scrollTop) scroller.scrollTop = top;
    else if (top + ROW > scroller.scrollTop + height) scroller.scrollTop = top + ROW - height;
  }

  async function reloadCurrent() {
    const id = currentId;
    if (id === undefined) return;
    const [row] = (await attempt(() => api.browserRows([id]))) ?? [];
    if (row) rows.set(id, row);
    const [p, i] = await Promise.all([api.previewCard(id).catch(() => null), api.cardInfo(id).catch(() => null)]);
    preview = p;
    info = i;
  }

  function edit() {
    if (!preview) return;
    app.overlay = { kind: "edit", noteId: preview.noteId, onDone: () => void reloadCurrent() };
  }

  async function toggleSuspend() {
    const id = currentId;
    if (id === undefined) return;
    const suspended = currentRow?.state === "suspended";
    const ok = await attempt(async () => {
      await (suspended ? api.restoreCards([id]) : api.suspendCards([id]));
      return true;
    });
    if (ok) {
      toast(suspended ? "Card unsuspended" : "Card suspended");
      await reloadCurrent();
    }
  }

  async function flag(n: number) {
    const id = currentId;
    if (id === undefined) return;
    const value = currentRow?.state === `flag${n}` ? 0 : n;
    if ((await attempt(() => api.setFlag([id], value))) !== undefined) await reloadCurrent();
  }

  function remove() {
    const id = currentId;
    if (id === undefined) return;
    app.overlay = {
      kind: "confirm",
      title: "Delete note?",
      text: "The note and all its cards will be deleted, along with their history.",
      action: "Delete",
      danger: true,
      run: async () => {
        await api.removeNotesOfCards([id]);
        toast("Note deleted");
        await search(true);
        void refresh();
      },
    };
  }

  function playAudio(which: "q" | "a", idx: number) {
    const file = (which === "q" ? preview?.questionAudio : preview?.answerAudio)?.[idx];
    if (file) playFiles([file]);
  }

  onMount(() => {
    const off = pushKeys((k) => {
      if (k.typing) {
        // the search box: leave it with Enter, Escape or the arrow keys
        if (document.activeElement !== input) return false;
        if (k.key === "Enter" || k.key === "Escape" || k.key === "ArrowDown") {
          input.blur();
          return true;
        }
        return false;
      }
      if (k.ctrl && ["1", "2", "3", "4"].includes(k.key)) {
        void flag(Number(k.key));
        return true;
      }
      if (k.ctrl || k.alt) return false;
      switch (k.key) {
        case "/":
        case "f":
          input.focus();
          input.select();
          return true;
        case "Escape":
        case "Backspace":
          return up();
      }
      if (!showCards) {
        switch (k.key) {
          case "h":
          case "ArrowLeft":
            moveTile(-1, 0);
            return true;
          case "l":
          case "ArrowRight":
            moveTile(1, 0);
            return true;
          case "j":
          case "ArrowDown":
            moveTile(0, 1);
            return true;
          case "k":
          case "ArrowUp":
            moveTile(0, -1);
            return true;
          case "Enter":
          case "Space":
            open(tiles[tile]);
            return true;
        }
        return false;
      }
      switch (k.key) {
        case "j":
        case "ArrowDown":
          move(1);
          return true;
        case "k":
        case "ArrowUp":
          move(-1);
          return true;
        case "PageDown":
          move(Math.floor(height / ROW));
          return true;
        case "PageUp":
          move(-Math.floor(height / ROW));
          return true;
        case "G":
        case "End":
          move(ids.length);
          return true;
        case "Home":
          move(-ids.length);
          return true;
        case "Space":
          side = side === "question" ? "answer" : "question";
          return true;
        case "e":
        case "Enter":
          edit();
          return true;
        case "s":
          void toggleSuspend();
          return true;
        case "Delete":
          remove();
          return true;
      }
      return false;
    });
    app.browseQuery = "";
    return off;
  });
</script>

<div class="view">
  <div class="view-head">
    <div class="where">
      <span class="label crumbs">
        <button onclick={() => enter(null)}>All decks</button>
        {#each trail as d (d.id)}
          <i>›</i><button onclick={() => enter(d.id)}>{d.name}</button>
        {/each}
        {#if showCards}
          <i>·</i><span>{searching && ids.length === 0 ? "Searching …" : `${fmtNum(ids.length)} ${ids.length === 1 ? "card" : "cards"}`}</span>
        {/if}
      </span>
      <h1 class="view-title">{node ? node.name : "Cards"}</h1>
    </div>
    <label class="search">
      <Search size={16} strokeWidth={1.75} />
      <input
        bind:this={input}
        bind:value={query}
        placeholder={node ? `Search in ${node.name}` : "Search all decks"}
        spellcheck="false"
      />
      <kbd>/</kbd>
    </label>
  </div>

  <div class="stage fill">
    {#if showCards}
      <div class="split">
        <div class="card list">
          <div class="cols label"><span>Note</span><span>Deck</span><span>Due</span><span>Interval</span></div>
          <div class="scroll" bind:this={scroller} bind:clientHeight={height} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
            {#if error}
              <div class="empty"><p>{error}</p></div>
            {:else if ids.length === 0 && !searching}
              <div class="empty"><p>No cards found.</p></div>
            {:else}
              <div class="spacer" style:height="{ids.length * ROW}px">
                {#each visible as id, i (id)}
                  {@const row = rows.get(id)}
                  {@const at = first + i}
                  <div
                    class="row {row?.state ?? ''}"
                    class:on={at === index}
                    style:top="{at * ROW}px"
                    role="button"
                    tabindex="-1"
                    onclick={() => (index = at)}
                    ondblclick={edit}
                    onkeydown={() => {}}
                  >
                    {#if row}
                      <span class="main">
                        {#if row.state.startsWith("flag")}<i class="dot" style:color={FLAG_COLORS[Number(row.state.slice(4))] ?? "var(--muted)"}></i>{/if}
                        <span class="txt">{row.cells[0]}</span>
                      </span>
                      <span class="sub">{row.cells[1].split("::").at(-1)}</span>
                      <span class="sub num">{row.cells[3]}</span>
                      <span class="sub num">{row.cells[4]}</span>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        </div>

        <aside class="card side">
          {#if preview}
            <div class="card-head">
              <span class="title">{side === "question" ? "Question" : "Answer"}</span>
              <span class="faint small"><kbd>␣</kbd> flip</span>
            </div>
            <div class="frame">
              <CardFrame
                html={side === "question" ? preview.question : preview.answer}
                css={preview.css}
                templateIdx={preview.templateIdx}
                {side}
                onaudio={playAudio}
              />
            </div>
            {#if info}
              <div class="rows meta">
                <div><span>Deck</span><b>{info.deck.replaceAll("::", " › ")}</b></div>
                <div><span>Note type</span><b>{info.notetype} · {info.cardType}</b></div>
                <div><span>Due</span><b>{info.dueDate ? fmtTimestamp(info.dueDate) : info.duePosition !== null ? `New, position ${fmtNum(info.duePosition)}` : "–"}</b></div>
                <div><span>Interval</span><b>{info.intervalDays ? fmtInterval(info.intervalDays) : "–"}</b></div>
                <div><span>Reviews</span><b class="num">{fmtNum(info.reviews)} · {fmtNum(info.lapses)} forgotten</b></div>
                {#if info.retrievability !== null}
                  <div><span>Retrievability</span><b class="num">{fmtPercent(info.retrievability * 100)}</b></div>
                {/if}
                <div><span>Added</span><b>{fmtTimestamp(info.added)}</b></div>
              </div>
            {/if}
            <div class="actions">
              <button class="pill small" onclick={edit}>Edit <kbd>e</kbd></button>
              <button class="pill small ghost" onclick={toggleSuspend}>
                {currentRow?.state === "suspended" ? "Unsuspend" : "Suspend"} <kbd>s</kbd>
              </button>
              <button class="pill small ghost" onclick={remove}>Delete <kbd>Del</kbd></button>
            </div>
          {:else}
            <div class="empty"><p>No card selected.</p></div>
          {/if}
        </aside>
      </div>
    {:else}
      {#snippet box(d: DeckNode | null, key: string)}
        {@const at = tileAt(key)}
        <button
          use:lift
          class="card lift tile"
          class:all={d === null}
          class:sel={at === tile}
          data-tile
          onmousemove={(e) => hover(e, at)}
          onclick={() => open(tiles[at])}
        >
          <span class="name">{d ? d.name : "All cards"}</span>
          <span class="count num">
            {fmtNum(d ? d.total : (node?.total ?? app.cardCount))} cards{#if d && d.children.length > 0}<i>·</i>{d.children.length} decks{/if}
          </span>
          {#if d}
            <span class="line" title="{fmtNum(d.total - d.newWaiting)} of {fmtNum(d.total)} studied"><i style:width="{learnedShare(d) * 100}%"></i></span>
          {:else}
            <span class="line none"></span>
          {/if}
        </button>
      {/snippet}

      {#key deckId}
        <div class="decks scroll roomy rise" bind:this={grid}>
          {#each groups as g (g.head?.id ?? 0)}
            {#if g.head}
              {@const at = tileAt(`h${g.head.id}`)}
              <button
                class="group"
                class:sel={at === tile}
                data-tile
                onmousemove={(e) => hover(e, at)}
                onclick={() => open(tiles[at])}
              >
                <span class="title">{g.head.name}</span>
                <span class="label">{fmtNum(g.head.total)} cards</span>
                <ChevronRight size={16} strokeWidth={1.75} />
              </button>
            {/if}
            <div class="tiles">
              {#if !g.head}{@render box(null, "all")}{/if}
              {#each g.decks as d (d.id)}{@render box(d, `d${d.id}`)}{/each}
            </div>
          {/each}
        </div>
      {/key}
    {/if}
  </div>
</div>

<style>
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    width: min(100%, 460px);
    height: 44px;
    padding: 0 12px 0 16px;
    border-radius: var(--r-pill);
    background: var(--surface-2);
    color: var(--muted);
    cursor: text;
  }
  .search:focus-within {
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--fg);
    user-select: text;
  }
  .search input::placeholder {
    color: var(--faint);
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 16px;
    white-space: nowrap;
  }
  .crumbs button {
    font: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
    color: inherit;
  }
  .crumbs button:hover {
    color: var(--fg);
  }
  .crumbs i {
    font-style: normal;
    color: var(--faint);
  }
  .where {
    min-width: 0;
  }
  .where .view-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fill {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  /* --- decks ------------------------------------------------------------- */
  .decks {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: var(--gap);
  }
  .tile {
    height: 138px;
    padding: 18px 22px 20px;
    gap: 0;
    text-align: left;
    overflow: hidden;
  }
  .tile.all {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .tile.sel,
  .tile.all.sel {
    box-shadow: inset 0 0 0 1.5px var(--line-strong);
  }
  .name {
    font-family: var(--serif);
    font-variation-settings: var(--serif-cut);
    font-size: 25px;
    font-weight: 360;
    letter-spacing: -0.02em;
    line-height: 1.15;
    /* up to two lines, so lesson names stay readable */
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .count {
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--muted);
    white-space: nowrap;
  }
  .count i {
    font-style: normal;
    color: var(--faint);
  }
  /* how much of the deck has been studied */
  .line {
    margin-top: 10px;
    height: 2px;
    border-radius: 2px;
    background: var(--surface-3);
    flex: none;
  }
  .line.none {
    background: transparent;
  }
  .line i {
    display: block;
    height: 100%;
    min-width: 2px;
    border-radius: 2px;
    background: var(--accent);
  }
  .group {
    display: flex;
    align-items: center;
    gap: 12px;
    align-self: flex-start;
    height: 36px;
    margin: 8px 0 -6px -12px;
    padding: 0 10px 0 12px;
    border-radius: var(--r-pill);
    color: var(--muted);
  }
  .group .title {
    color: var(--fg);
  }
  .group:hover,
  .group.sel {
    background: var(--surface-2);
  }

  /* --- cards ------------------------------------------------------------- */
  .split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(300px, 400px);
    gap: var(--gap);
  }
  .list {
    padding: 10px;
    gap: 0;
    min-height: 0;
  }
  .cols,
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 150px 110px 86px;
    align-items: center;
    gap: 12px;
    padding: 0 16px;
  }
  .cols {
    height: 40px;
    flex: none;
  }
  .scroll {
    flex: 1;
    position: relative;
  }
  .spacer {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 46px;
    border-radius: 14px;
    cursor: pointer;
  }
  .row.on {
    background: var(--surface-2);
  }
  .row.suspended,
  .row.buried {
    opacity: 0.45;
  }
  .main {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .txt,
  .sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .txt {
    font-size: 14.5px;
  }
  .sub {
    font-size: 12.5px;
    color: var(--muted);
  }
  .side {
    gap: 14px;
    min-height: 0;
    overflow: hidden;
  }
  .frame {
    flex: 1;
    min-height: 160px;
    border-radius: var(--r-inner);
    background: var(--surface-2);
    overflow: hidden;
  }
  .small {
    font-size: 12px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .meta {
    flex: none;
  }
  .meta div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 7px 0;
    font-size: 12.5px;
    color: var(--muted);
  }
  .meta b {
    font-weight: 500;
    color: var(--fg);
    text-align: right;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    flex: none;
  }
  @media (max-width: 980px) {
    .split {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
    }
  }
</style>
