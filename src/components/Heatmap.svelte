<script lang="ts">
  // Review activity per day, one column per week (Monday on top).
  import type { DayReviews } from "../lib/api";
  import { dayDate, fmtDate, fmtMonth, fmtNum } from "../lib/format";
  import { portal } from "../lib/portal";

  let {
    reviews,
    nextDayAt,
    maxWeeks = 53,
  }: { reviews: DayReviews[]; nextDayAt: number; maxWeeks?: number } = $props();

  const MIN_CELL = 12;
  const MAX_CELL = 24;
  const GAP = 3;
  const LABELS = 22;

  let width = $state(0);
  let tip = $state<{ x: number; y: number; text: string } | null>(null);

  const weeks = $derived(
    Math.max(4, Math.min(maxWeeks, Math.floor((width - LABELS + GAP) / (MIN_CELL + GAP)))),
  );
  // Once all weeks fit, the cells grow a little to use the width.
  const cell = $derived(
    Math.max(MIN_CELL, Math.min(MAX_CELL, Math.floor((width - LABELS + GAP) / weeks - GAP))),
  );

  type Cell = { day: number; count: number; level: number; date: Date } | null;

  const grid = $derived.by(() => {
    const byDay = new Map(reviews.map((r) => [r.day, r.total]));
    const today = dayDate(nextDayAt, 0);
    const weekday = (today.getDay() + 6) % 7; // Monday = 0
    // Levels follow the distribution of the shown period, so a heavy day
    // long ago does not wash out the rest.
    const first = -(weekday + (weeks - 1) * 7);
    const shown = reviews.filter((r) => r.day >= first && r.total > 0).map((r) => r.total);
    shown.sort((a, b) => a - b);
    const q = (p: number) => shown[Math.min(shown.length - 1, Math.floor(p * shown.length))] ?? 0;
    const cuts = [q(0.25), q(0.5), q(0.75)];
    const level = (n: number) => (n === 0 ? 0 : 1 + cuts.filter((c) => n > c).length);

    const columns: { cells: Cell[]; month: string }[] = [];
    let lastMonth = -1;
    for (let w = 0; w < weeks; w++) {
      const cells: Cell[] = [];
      let month = "";
      for (let d = 0; d < 7; d++) {
        const day = first + w * 7 + d;
        if (day > 0) {
          cells.push(null);
          continue;
        }
        const date = dayDate(nextDayAt, day);
        if (d === 0 && date.getMonth() !== lastMonth) {
          month = fmtMonth(date);
          lastMonth = date.getMonth();
        }
        const count = byDay.get(day) ?? 0;
        cells.push({ day, count, level: level(count), date });
      }
      columns.push({ cells, month });
    }
    // The first column is labelled whatever week of its month it is; if the
    // next month starts right after it, the two names would run into each other.
    if (columns[1]?.month) columns[0].month = "";
    return columns;
  });

  function hover(e: MouseEvent, cell: Cell) {
    if (!cell) return;
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const text =
      cell.count === 0
        ? `${fmtDate(cell.date)} · nothing studied`
        : `${fmtDate(cell.date)} · ${fmtNum(cell.count)} ${cell.count === 1 ? "review" : "reviews"}`;
    tip = { x: box.left + box.width / 2, y: box.top, text };
  }
</script>

<div class="heat" bind:clientWidth={width} style:--cell="{cell}px" style:--gap="{GAP}px">
  {#if width > 0}
    <div class="months" style:padding-left="{LABELS}px">
      {#each grid as col, i (i)}
        <span>{col.month}</span>
      {/each}
    </div>
    <div class="body">
      <div class="days" style:width="{LABELS}px">
        <span>Mo</span><span></span><span>We</span><span></span><span>Fr</span><span></span><span></span>
      </div>
      {#each grid as col, i (i)}
        <div class="col">
          {#each col.cells as cell, d (d)}
            {#if cell}
              <i
                class="l{cell.level}"
                class:today={cell.day === 0}
                role="presentation"
                onmouseenter={(e) => hover(e, cell)}
                onmouseleave={() => (tip = null)}
              ></i>
            {:else}
              <i class="none"></i>
            {/if}
          {/each}
        </div>
      {/each}
    </div>
  {/if}
</div>

{#if tip}
  <div class="tip" use:portal style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>
{/if}

<style>
  .heat {
    width: 100%;
    min-width: 0;
    overflow: hidden;
  }
  .months {
    display: flex;
    gap: var(--gap);
    height: 16px;
    margin-bottom: 4px;
  }
  .months span {
    width: var(--cell);
    flex: none;
    font-family: var(--font);
    font-weight: 600;
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--faint);
    white-space: nowrap;
  }
  .body {
    display: flex;
    gap: var(--gap);
  }
  .days {
    display: grid;
    grid-template-rows: repeat(7, var(--cell));
    gap: var(--gap);
    margin-right: calc(var(--gap) * -1);
    flex: none;
    font-family: var(--font);
    font-weight: 600;
    font-size: 9.5px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--faint);
    line-height: var(--cell);
  }
  .col {
    display: grid;
    grid-template-rows: repeat(7, var(--cell));
    gap: var(--gap);
    flex: none;
  }
  i {
    width: var(--cell);
    height: var(--cell);
    border-radius: calc(var(--cell) * 0.22);
    background: var(--surface-2);
  }
  i.none {
    background: transparent;
  }
  i.l1 {
    background: color-mix(in oklab, var(--accent) 24%, var(--surface-2));
  }
  i.l2 {
    background: color-mix(in oklab, var(--accent) 46%, var(--surface-2));
  }
  i.l3 {
    background: color-mix(in oklab, var(--accent) 70%, var(--surface-2));
  }
  i.l4 {
    background: var(--accent);
  }
  i.today {
    box-shadow: 0 0 0 1.5px var(--bg), 0 0 0 2.5px var(--muted);
  }
  .tip {
    position: fixed;
    z-index: 50;
    transform: translate(-50%, calc(-100% - 8px));
    padding: 5px 11px;
    border-radius: var(--r-pill);
    background: var(--fg);
    color: var(--bg);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    pointer-events: none;
  }
</style>
