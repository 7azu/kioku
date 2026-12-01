<script lang="ts">
  // Every kanji on the cards as a tile: learned or not, and how well it sits.
  import { onMount } from "svelte";

  import Segmented from "../components/Segmented.svelte";
  import { api, type KanjiStat } from "../lib/api";
  import { app, attempt, browse, saveSettings } from "../lib/app.svelte";
  import { fmtInterval, fmtNum, fmtPercent, fmtTimestamp } from "../lib/format";
  import { plain, pushKeys } from "../lib/keys";

  const TILE = 46;
  const GAP = 6;
  const BUTTONS = [
    { label: "Again", color: "var(--again)" },
    { label: "Hard", color: "var(--hard)" },
    { label: "Good", color: "var(--good)" },
    { label: "Easy", color: "var(--easy)" },
  ];

  let list = $state<KanjiStat[]>([]);
  let loading = $state(true);
  let index = $state(0);
  let width = $state(0);
  let grid = $state<HTMLElement>();

  let color = $state<"correct" | "strength">(app.settings.kanjiColor ?? "correct");
  let fields = $state<"word" | "all">(app.settings.kanjiAllFields ? "all" : "word");
  let hardIsWrong = $state(app.settings.kanjiHardIsWrong ?? false);

  const cols = $derived(Math.max(1, Math.floor((width + GAP) / (TILE + GAP))));
  const seen = $derived(list.filter((k) => k.seenCards > 0).length);
  const current = $derived<KanjiStat | undefined>(list[Math.min(index, list.length - 1)]);

  function answers(k: KanjiStat): number {
    return k.buttons[0] + k.buttons[1] + k.buttons[2] + k.buttons[3];
  }

  /** Share of answers that count as right, or null without answers. */
  function correct(k: KanjiStat): number | null {
    const total = answers(k);
    if (total === 0) return null;
    const wrong = k.buttons[0] + (hardIsWrong ? k.buttons[1] : 0);
    return (total - wrong) / total;
  }

  /** 0 = not studied yet, 1–4 = weak to solid. */
  function level(k: KanjiStat): number {
    if (k.seenCards === 0) return 0;
    if (color === "strength") {
      const d = k.avgIntervalDays;
      return d < 3 ? 1 : d < 14 ? 2 : d < 45 ? 3 : 4;
    }
    const c = correct(k) ?? 0;
    return c < 0.6 ? 1 : c < 0.8 ? 2 : c < 0.92 ? 3 : 4;
  }

  let run = 0;
  async function load() {
    const mine = ++run;
    loading = true;
    const result = await attempt(() => api.kanjiGrid(fields === "all"));
    if (mine !== run) return;
    list = result ?? [];
    index = Math.min(index, Math.max(0, list.length - 1));
    loading = false;
    // Someone who never presses "Again" uses "Hard" for a miss. Until the
    // switch is set by hand, follow that habit so the colours say something.
    if (app.settings.kanjiHardIsWrong === undefined) {
      const again = list.reduce((sum, k) => sum + k.buttons[0], 0);
      const hard = list.reduce((sum, k) => sum + k.buttons[1], 0);
      if (again === 0 && hard > 0) hardIsWrong = true;
    }
  }

  $effect(() => {
    void fields;
    void load();
  });

  // Remember the choices.
  $effect(() => {
    const s = app.settings;
    const changed =
      (s.kanjiColor ?? "correct") !== color ||
      !!s.kanjiAllFields !== (fields === "all") ||
      !!s.kanjiHardIsWrong !== hardIsWrong;
    if (changed) void saveSettings({ kanjiColor: color, kanjiAllFields: fields === "all", kanjiHardIsWrong: hardIsWrong });
  });

  function move(step: number) {
    if (list.length === 0) return;
    index = Math.max(0, Math.min(list.length - 1, index + step));
    queueMicrotask(() => grid?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }

  function open(k: KanjiStat | undefined) {
    if (k) browse(k.kanji);
  }

  onMount(() =>
    pushKeys((k) => {
      if (!plain(k)) return false;
      switch (k.key) {
        case "l":
        case "ArrowRight":
          move(1);
          return true;
        case "h":
        case "ArrowLeft":
          move(-1);
          return true;
        case "j":
        case "ArrowDown":
          move(cols);
          return true;
        case "k":
        case "ArrowUp":
          move(-cols);
          return true;
        case "Enter":
          open(current);
          return true;
        case "c":
          color = color === "correct" ? "strength" : "correct";
          return true;
        case "f":
          fields = fields === "word" ? "all" : "word";
          return true;
        case "w":
          hardIsWrong = !hardIsWrong;
          return true;
      }
      return false;
    }),
  );
</script>

<div class="view">
  <div class="view-head">
    <div>
      <span class="label">
        {loading && list.length === 0 ? "Counting …" : `${fmtNum(seen)} of ${fmtNum(list.length)} studied`}
      </span>
      <h1 class="view-title">Kanji</h1>
    </div>
    <div class="controls">
      <div class="control">
        <span class="label">Colour <kbd>c</kbd></span>
        <Segmented bind:value={color} options={[{ value: "correct", label: "Correct" }, { value: "strength", label: "Strength" }]} />
      </div>
      <div class="control">
        <span class="label">Fields <kbd>f</kbd></span>
        <Segmented bind:value={fields} options={[{ value: "word", label: "Word" }, { value: "all", label: "All" }]} />
      </div>
    </div>
  </div>

  {#if list.length > 0}
    <div class="split stage">
      <div class="card board">
        <div class="scroll">
          <div class="tiles" bind:this={grid} bind:clientWidth={width} role="grid" aria-label="Kanji">
            {#each list as k, i (k.kanji)}
              <button
                class="tile l{level(k)}"
                class:on={i === index}
                tabindex="-1"
                onclick={() => (index = i)}
                ondblclick={() => open(k)}
              >
                {k.kanji}
              </button>
            {/each}
          </div>
        </div>
        <div class="legend faint">
          <span class="scale">
            {color === "correct" ? "often wrong" : "fresh"}
            <i class="tile l1"></i><i class="tile l2"></i><i class="tile l3"></i><i class="tile l4"></i>
            {color === "correct" ? "almost always right" : "long intervals"}
          </span>
          <span class="scale"><i class="tile l0"></i> not studied yet</span>
          <span class="keys"><kbd>h</kbd><kbd>j</kbd><kbd>k</kbd><kbd>l</kbd> move</span>
        </div>
      </div>

      {#if current}
        {@const total = answers(current)}
        {@const rate = correct(current)}
        <aside class="card side">
          <div class="glyph">{current.kanji}</div>
          <span class="badge">
            {current.seenCards > 0 ? `Studied since ${fmtTimestamp(current.firstSeen)}` : "Not studied yet"}
          </span>

          <div class="figures">
            <div>
              <div class="display">{fmtPercent(rate === null ? null : rate * 100)}</div>
              <span class="label">Correct</span>
            </div>
            <div>
              <div class="display sm">{current.seenCards > 0 ? fmtInterval(Math.round(current.avgIntervalDays)) : "–"}</div>
              <span class="label">Interval</span>
            </div>
          </div>

          <div class="meters">
            {#each BUTTONS as b, i (b.label)}
              <div class="meter" class:wrong={i === 0 || (i === 1 && hardIsWrong)}>
                <span><i class="dot" style:color={b.color}></i>{b.label}</span>
                <div class="line"><i style:width="{total ? (current.buttons[i] / total) * 100 : 0}%" style:background={b.color}></i></div>
                <b class="num">{fmtNum(current.buttons[i])}</b>
              </div>
            {/each}
          </div>

          <label class="toggle">
            <span>Count “Hard” as wrong <kbd>w</kbd></span>
            <input type="checkbox" class="switch" bind:checked={hardIsWrong} />
          </label>

          <div class="rows meta">
            <div><span>Answers</span><b class="num">{fmtNum(total)}</b></div>
            <div><span>Cards</span><b class="num">{fmtNum(current.seenCards)} of {fmtNum(current.cards)} studied</b></div>
          </div>

          {#if current.words.length > 0}
            <div class="words">
              {#each current.words as w (w)}<span class="word">{w}</span>{/each}
            </div>
          {/if}

          <button class="pill small" onclick={() => open(current)}>Show cards <kbd>↵</kbd></button>
        </aside>
      {/if}
    </div>
  {:else if !loading}
    <div class="empty">
      <p>There are no kanji in your cards.{fields === "word" ? " “All” searches example sentences as well." : ""}</p>
    </div>
  {/if}
</div>

<style>
  .controls {
    display: flex;
    gap: 22px;
  }
  .control {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 7px;
  }
  .control .label {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(280px, 340px);
    gap: var(--gap);
  }
  .board {
    padding: 22px 12px 16px 22px;
    gap: 14px;
    min-height: 0;
  }
  .scroll {
    flex: 1;
    padding-right: 10px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, 46px);
    gap: 6px;
    justify-content: space-between;
    padding: 3px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    font-size: 23px;
    font-weight: 400;
    line-height: 1;
    background: var(--surface-2);
    color: var(--fg);
    transition: background 0.2s var(--ease);
  }
  .tile.l0 {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line);
    color: var(--faint);
  }
  .tile.l1 {
    background: color-mix(in oklab, var(--accent) 14%, var(--surface-2));
  }
  .tile.l2 {
    background: color-mix(in oklab, var(--accent) 34%, var(--surface-2));
  }
  .tile.l3 {
    background: color-mix(in oklab, var(--accent) 62%, var(--surface-2));
    color: var(--on-accent);
  }
  .tile.l4 {
    background: var(--accent);
    color: var(--on-accent);
  }
  .tile.on {
    box-shadow:
      0 0 0 2px var(--surface),
      0 0 0 3.5px var(--fg);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 22px;
    padding-right: 10px;
    font-size: 12px;
    flex: none;
  }
  .scale,
  .keys {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .keys {
    margin-left: auto;
    gap: 4px;
  }
  .legend .tile {
    width: 12px;
    height: 12px;
    border-radius: 3.5px;
  }
  .side {
    gap: 16px;
    min-height: 0;
    overflow-y: auto;
    align-items: flex-start;
  }
  .glyph {
    font-size: 124px;
    font-weight: 300;
    line-height: 1.1;
    letter-spacing: -0.02em;
    margin: -8px 0 -6px;
  }
  .figures {
    display: flex;
    gap: 34px;
  }
  .figures .display {
    font-size: 42px;
    margin-bottom: 7px;
  }
  .figures .display.sm {
    font-size: 26px;
    padding-top: 13px;
  }
  .meters {
    align-self: stretch;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .meter {
    display: grid;
    grid-template-columns: 86px 1fr 38px;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--muted);
  }
  .meter span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .meter b {
    text-align: right;
    font-weight: 500;
    color: var(--fg);
  }
  .line {
    height: 2px;
    border-radius: 2px;
    background: var(--surface-3);
  }
  .line i {
    display: block;
    height: 100%;
    border-radius: 2px;
  }
  .toggle {
    align-self: stretch;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 12.5px;
    color: var(--muted);
    cursor: pointer;
  }
  .toggle span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .switch {
    appearance: none;
    flex: none;
    width: 34px;
    height: 20px;
    border-radius: var(--r-pill);
    background: var(--surface-3);
    position: relative;
    cursor: pointer;
    transition: background 0.18s var(--ease);
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--muted);
    transition:
      transform 0.18s var(--ease),
      background 0.18s var(--ease);
  }
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::after {
    transform: translateX(14px);
    background: var(--on-accent);
  }
  .meta {
    align-self: stretch;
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
  }
  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .word {
    padding: 4px 11px;
    border-radius: var(--r-pill);
    background: var(--surface-2);
    font-size: 14px;
  }
  @media (max-width: 900px) {
    .split {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .side {
      max-height: 40vh;
    }
  }
</style>
