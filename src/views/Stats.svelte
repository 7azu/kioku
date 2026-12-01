<script lang="ts">
  import Bars from "../components/Bars.svelte";
  import Heatmap from "../components/Heatmap.svelte";
  import Segmented from "../components/Segmented.svelte";
  import { app } from "../lib/app.svelte";
  import { dayDate, fmtDuration, fmtNum, fmtPercent, fmtShortDate, percent } from "../lib/format";
  import { lift } from "../lib/lift";

  let range = $state<30 | 90 | 365>(30);
  const stats = $derived(app.stats);

  const history = $derived.by(() => {
    if (!stats) return { values: [], labels: [], tips: [], total: 0, millis: 0, days: 0 };
    const byDay = new Map(stats.reviews.map((r) => [r.day, r]));
    // one bar per day, or per week for the long range
    const bucket = range === 365 ? 7 : 1;
    const values: number[] = [];
    const labels: string[] = [];
    const tips: string[] = [];
    let total = 0;
    let millis = 0;
    let days = 0;
    for (let start = -range + 1; start <= 0; start += bucket) {
      let sum = 0;
      for (let d = start; d < start + bucket && d <= 0; d++) {
        const r = byDay.get(d);
        if (!r) continue;
        sum += r.total;
        total += r.total;
        millis += r.millis;
        if (r.total > 0) days += 1;
      }
      const date = dayDate(stats.nextDayAt, start);
      values.push(sum);
      const step = range === 30 ? 5 : range === 90 ? 15 : 8;
      labels.push(values.length % step === 1 ? fmtShortDate(date).replace(".", "") : "");
      tips.push(`${bucket === 7 ? "week from " : ""}${fmtShortDate(date)} · ${fmtNum(sum)}`);
    }
    return { values, labels, tips, total, millis, days };
  });

  const hours = $derived.by(() => {
    if (!stats) return { values: [], labels: [], tips: [] };
    return {
      values: stats.hours.map((h) => h.total),
      labels: stats.hours.map((_, i) => (i % 6 === 0 ? `${i}` : "")),
      tips: stats.hours.map((h, i) => `${i}:00 · ${fmtNum(h.total)} · ${fmtPercent(percent(h.correct, h.total))} correct`),
    };
  });

  const buttons = $derived.by(() => {
    if (!stats) return [];
    const sum = [0, 0, 0, 0];
    for (const list of [stats.buttons.learning, stats.buttons.young, stats.buttons.mature]) {
      list.forEach((n, i) => i < 4 && (sum[i] += n));
    }
    const all = Math.max(1, sum.reduce((a, b) => a + b, 0));
    const names = ["Again", "Hard", "Good", "Easy"];
    const colors = ["var(--again)", "var(--hard)", "var(--good)", "var(--easy)"];
    return sum.map((n, i) => ({ label: names[i], color: colors[i], value: n, share: n / all }));
  });

  const retention = $derived.by(() => {
    if (!stats) return [];
    const r = stats.retention;
    const row = (label: string, x: typeof r.today) => ({
      label,
      young: percent(x.youngPassed, x.youngPassed + x.youngFailed),
      mature: percent(x.maturePassed, x.maturePassed + x.matureFailed),
      all: percent(x.youngPassed + x.maturePassed, x.youngPassed + x.maturePassed + x.youngFailed + x.matureFailed),
    });
    return [row("Today", r.today), row("Yesterday", r.yesterday), row("Week", r.week), row("Month", r.month), row("Year", r.year), row("All time", r.allTime)];
  });

  const addedMonth = $derived(stats ? stats.added.filter((a) => a.day > -30).reduce((s, a) => s + a.count, 0) : 0);
</script>

<div class="view">
  <div class="view-head">
    <div>
      <span class="label">{stats ? `${fmtNum(stats.streak.totalReviews)} reviews in total` : ""}</span>
      <h1 class="view-title">Statistics</h1>
    </div>
  </div>

  {#if stats}
    <div class="grid scroll roomy stage">
      <article use:lift class="card lift wide">
        <div class="card-head"><span class="title">Activity</span><span class="label">Last 12 months</span></div>
        <div class="figures">
          <div><div class="display">{fmtNum(stats.streak.current)}</div><span class="label">Current streak</span></div>
          <div><div class="display">{fmtNum(stats.streak.longest)}</div><span class="label">Longest streak</span></div>
          <div><div class="display">{fmtNum(stats.streak.daysStudied)}</div><span class="label">Days studied</span></div>
          <div><div class="display">{fmtNum(stats.today.answered)}</div><span class="label">Today</span></div>
        </div>
        <Heatmap reviews={stats.reviews} nextDayAt={stats.nextDayAt} />
      </article>

      <article use:lift class="card lift two">
        <div class="card-head">
          <span class="title">Reviews</span>
          <Segmented bind:value={range} options={[{ value: 30, label: "30 d" }, { value: 90, label: "90 d" }, { value: 365, label: "1 y" }]} />
        </div>
        <div class="figures">
          <div><div class="display">{fmtNum(history.total)}</div><span class="label">Cards</span></div>
          <div><div class="display">{fmtNum(Math.round(history.total / range))}</div><span class="label">Ø per day</span></div>
          <div><div class="display sm">{fmtDuration(history.millis)}</div><span class="label">Study time</span></div>
        </div>
        <div class="bottom"><Bars values={history.values} labels={history.labels} tips={history.tips} height={150} /></div>
      </article>

      <article use:lift class="card lift">
        <div class="card-head"><span class="title">Time of day</span><span class="label">1 year</span></div>
        <p class="muted small">When you study, by hour.</p>
        <div class="bottom"><Bars values={hours.values} labels={hours.labels} tips={hours.tips} height={150} /></div>
      </article>

      <article use:lift class="card lift">
        <div class="card-head"><span class="title">Answers</span><span class="label">1 year</span></div>
        <div class="meters">
          {#each buttons as b (b.label)}
            <div class="meter">
              <span><i class="dot" style:color={b.color}></i>{b.label}</span>
              <div class="line"><i style:width="{b.share * 100}%" style:background={b.color}></i></div>
              <b class="num">{fmtPercent(b.share * 100)}</b>
            </div>
          {/each}
        </div>
      </article>

      <article use:lift class="card lift outline">
        <div class="card-head"><span class="title">Retention</span><span class="label">Young · Mature · All</span></div>
        <div class="rows table">
          {#each retention as r (r.label)}
            <div class="trow">
              <span>{r.label}</span>
              <b class="num">{fmtPercent(r.young)}</b><b class="num">{fmtPercent(r.mature)}</b><b class="num strong">{fmtPercent(r.all, 1)}</b>
            </div>
          {/each}
        </div>
      </article>

      <article use:lift class="card lift">
        <div class="card-head"><span class="title">Collection</span></div>
        <div class="figures">
          <div><div class="display">{fmtNum(app.cardCount)}</div><span class="label">Cards</span></div>
          <div><div class="display">{fmtNum(addedMonth)}</div><span class="label">New in 30 d</span></div>
        </div>
        <div class="rows table">
          <div class="trow"><span>Mature</span><b class="num strong">{fmtNum(stats.cardCounts.mature)}</b></div>
          <div class="trow"><span>Young</span><b class="num strong">{fmtNum(stats.cardCounts.young)}</b></div>
          <div class="trow"><span>Not seen yet</span><b class="num strong">{fmtNum(stats.cardCounts.new)}</b></div>
        </div>
      </article>
    </div>
  {/if}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    /* Rows take their content height; the grid scrolls instead of squeezing them. */
    grid-auto-rows: max-content;
    gap: var(--gap);
    align-content: start;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .two {
    grid-column: span 2;
  }
  .card {
    gap: 18px;
    min-height: 250px;
  }
  .figures {
    display: flex;
    flex-wrap: wrap;
    gap: 14px 44px;
  }
  .figures .display {
    font-size: 44px;
    margin-bottom: 8px;
  }
  .figures .display.sm {
    font-size: 30px;
    padding-top: 12px;
  }
  .small {
    font-size: 12.5px;
  }
  .bottom {
    margin-top: auto;
  }
  .meters {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .meter {
    display: grid;
    grid-template-columns: 96px 1fr 44px;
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
    min-width: 2px;
    border-radius: 2px;
  }
  .table {
    margin-top: auto;
  }
  .trow {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 56px 56px 64px;
    padding: 8px 0;
    font-size: 13px;
    color: var(--muted);
  }
  .trow b {
    text-align: right;
    font-weight: 400;
  }
  .trow b.strong {
    font-weight: 500;
    color: var(--fg);
    grid-column-end: -1;
  }
  @media (max-width: 1000px) {
    .grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
