<script lang="ts">
  import CloudOff from "@lucide/svelte/icons/cloud-off";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Shuffle from "@lucide/svelte/icons/shuffle";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import { onMount } from "svelte";

  import Bars from "../components/Bars.svelte";
  import Heatmap from "../components/Heatmap.svelte";
  import Segmented from "../components/Segmented.svelte";
  import { app, canLearnMore, dueOf, go, learnMoreOf, practiseOf, saveSettings, study, syncNow } from "../lib/app.svelte";
  import {
    clockParts,
    dayDate,
    fmtDuration,
    fmtNum,
    fmtPercent,
    fmtShortDate,
    fmtSince,
    fmtWeekday,
    greeting,
    percent,
  } from "../lib/format";
  import { plain, pushKeys } from "../lib/keys";
  import { lift } from "../lib/lift";

  /** Height of the streak box from which the week row is shown. */
  const WEEK_FROM = 440;

  let now = $state(new Date());
  let range = $state<7 | 30>(7);
  let picked = $state<number | null>(null);

  // Empty decks have nothing to study, so the wheel leaves them out.
  const decks = $derived(app.decks.filter((d) => d.total > 0));
  const time = $derived(clockParts(now));
  const name = $derived((app.settings.userName ?? "").trim() || app.accountName);
  const stats = $derived(app.stats);

  // Selected deck: what the user picked, else the remembered one, else the
  // first deck with something due.
  const sel = $derived.by(() => {
    if (decks.length === 0) return -1;
    const wanted = picked ?? app.settings.homeDeck;
    const i = decks.findIndex((d) => d.id === wanted);
    if (i >= 0) return i;
    const due = decks.findIndex((d) => dueOf(d) > 0);
    return due >= 0 ? due : 0;
  });
  const deck = $derived(sel >= 0 ? decks[sel] : null);
  const due = $derived(deck ? dueOf(deck) : 0);
  /** Done for today, but the deck has new cards left for another round. */
  const more = $derived(deck !== null && due === 0 && canLearnMore(deck));

  function move(step: number) {
    if (decks.length === 0) return;
    const next = Math.max(0, Math.min(decks.length - 1, sel + step));
    picked = decks[next].id;
    void saveSettings({ homeDeck: picked });
  }

  function start() {
    if (deck && due > 0) study({ id: deck.id, name: deck.path });
  }

  function learnMore() {
    if (deck) learnMoreOf(deck);
  }

  function practice() {
    if (deck) practiseOf(deck);
  }

  // The sync pill says where the collection stands against the server.
  const server = $derived(!!app.sync.info?.endpoint);
  const failed = $derived(server && !app.sync.busy && app.sync.error !== null);
  const syncLabel = $derived.by(() => {
    if (!server) return "Set up sync";
    if (app.sync.busy) return "Syncing …";
    // the pill holds one sentence; the whole reason is in its tooltip
    if (app.sync.error) return app.sync.error.split(/(?<=[.!?])\s/)[0];
    const last = app.sync.info?.lastSync ?? null;
    return last ? `Synced ${fmtSince(last, now.getTime())}` : "Not synced yet";
  });
  const syncTitle = $derived.by(() => {
    if (!server) return "No sync server is set up yet: Settings › Sync";
    if (app.sync.busy) return "Syncing with your server";
    if (app.sync.error) return `${app.sync.error} Click to try again.`;
    return app.sync.media ? "Media files are still transferring" : "Sync now (Ctrl S)";
  });

  function sync() {
    // the pill shows how it went, so no message on success
    if (server) void syncNow(true);
    else go("settings");
  }

  // The icon turns while a sync runs and then finishes its turn, so it
  // never jumps back to where it started.
  let turning = $state(false);
  $effect(() => {
    if (app.sync.busy) turning = true;
  });

  const forecast = $derived.by(() => {
    if (!stats) return { values: [], labels: [], tips: [], tomorrow: 0, backlog: 0 };
    const byDay = new Map(stats.futureDue.map((d) => [d.day, d.count]));
    const backlog = stats.futureDue.filter((d) => d.day < 0).reduce((s, d) => s + d.count, 0);
    const values: number[] = [];
    const labels: string[] = [];
    const tips: string[] = [];
    for (let day = 1; day <= range; day++) {
      const n = byDay.get(day) ?? 0;
      const date = dayDate(stats.nextDayAt, day);
      values.push(n);
      labels.push(range === 7 ? fmtWeekday(date) : day % 5 === 0 || day === 1 ? String(date.getDate()) : "");
      tips.push(`${fmtShortDate(date)} · ${fmtNum(n)}`);
    }
    return { values, labels, tips, tomorrow: byDay.get(1) ?? 0, backlog };
  });

  // The running week, Monday first; days still ahead carry no count.
  let streakHeight = $state(0);
  const week = $derived.by(() => {
    if (!stats) return [];
    const byDay = new Map(stats.reviews.map((r) => [r.day, r.total]));
    const weekday = (dayDate(stats.nextDayAt, 0).getDay() + 6) % 7;
    return Array.from({ length: 7 }, (_, i) => {
      const day = i - weekday;
      return {
        day,
        label: fmtWeekday(dayDate(stats.nextDayAt, day)),
        count: day > 0 ? null : (byDay.get(day) ?? 0),
      };
    });
  });

  const retention = $derived.by(() => {
    if (!stats) return [];
    const rate = (r: (typeof stats.retention)["today"]) =>
      percent(r.youngPassed + r.maturePassed, r.youngPassed + r.maturePassed + r.youngFailed + r.matureFailed);
    return [
      { label: "Today", value: rate(stats.retention.today) },
      { label: "Week", value: rate(stats.retention.week) },
      { label: "Month", value: rate(stats.retention.month) },
      { label: "Year", value: rate(stats.retention.year) },
    ];
  });

  const counts = $derived.by(() => {
    if (!stats) return [];
    const c = stats.cardCounts;
    const rows = [
      { label: "New", value: c.new },
      { label: "Learning", value: c.learn + c.relearn },
      { label: "Young", value: c.young },
      { label: "Mature", value: c.mature },
      { label: "Suspended", value: c.suspended + c.buried },
    ];
    const max = Math.max(1, ...rows.map((r) => r.value));
    return rows.map((r) => ({ ...r, share: r.value / max }));
  });

  onMount(() => {
    const timer = setInterval(() => (now = new Date()), 20_000);
    const off = pushKeys((k) => {
      if (!plain(k)) return false;
      switch (k.key) {
        case "j":
        case "ArrowDown":
          move(1);
          return true;
        case "k":
        case "ArrowUp":
          move(-1);
          return true;
        case "Enter":
        case "Space":
          start();
          return true;
        case "f":
          practice();
          return true;
        case "m":
          learnMore();
          return true;
        case "o":
          if (deck) app.overlay = { kind: "options", deckId: deck.id };
          return true;
      }
      return false;
    });
    return () => {
      clearInterval(timer);
      off();
    };
  });
</script>

<div class="home">
  <section class="hero">
    <header class="intro-head">
      <div class="clock">{time[0]}<span class="colon">:</span>{time[1]}</div>
      <p class="greet">{greeting(name)}</p>
      <button class="pill small ghost sync" class:failed title={syncTitle} aria-busy={app.sync.busy} onclick={sync}>
        <span class="turn" class:on={turning} onanimationiteration={() => (turning = app.sync.busy)}>
          {#if server}<RefreshCw size={14} strokeWidth={1.75} />{:else}<CloudOff size={14} strokeWidth={1.75} />{/if}
        </span>
        <span class="text">{syncLabel}</span>
      </button>
    </header>

    {#if decks.length > 0 && app.cardCount > 0}
      <div class="wheel rise-late" role="listbox" aria-label="Choose deck" onwheel={(e) => move(e.deltaY > 0 ? 1 : -1)}>
        {#each decks as d, i (d.id)}
          {@const off = i - sel}
          <button
            class="deck"
            class:on={off === 0}
            role="option"
            aria-selected={off === 0}
            tabindex="-1"
            style:--off={off}
            style:--dist={Math.min(3, Math.abs(off))}
            onclick={() => (off === 0 ? start() : move(off))}
          >
            <span class="name">{d.name}</span>
            <span class="state">
              {#if dueOf(d) > 0}
                <i class="dot" style:color="var(--good)"></i>{fmtNum(dueOf(d))} due
              {:else}
                <i class="dot faint"></i>Done
              {/if}
            </span>
          </button>
        {/each}
      </div>

      <footer>
        {#if more}
          <button class="pill" title="Study another round of new cards today (m)" onclick={learnMore}>
            More cards <kbd>m</kbd>
          </button>
        {:else}
          <button class="pill primary" disabled={due === 0} onclick={start}>
            {due > 0 ? "Study" : "Done for today"}
            {#if due > 0}<kbd>↵</kbd>{/if}
          </button>
        {/if}
        {#if deck}
          <button class="icon-btn" aria-label="Free practice" title="Free practice, not rated (f)" onclick={practice}>
            <Shuffle size={17} strokeWidth={1.75} />
          </button>
          <button
            class="icon-btn"
            aria-label="Deck settings"
            title="Deck settings (o)"
            onclick={() => (app.overlay = { kind: "options", deckId: deck.id })}
          >
            <SlidersHorizontal size={17} strokeWidth={1.75} />
          </button>
        {/if}
        <span class="keys faint" title="Choose deck"><kbd>j</kbd><kbd>k</kbd></span>
      </footer>
    {:else if app.loaded}
      <div class="welcome">
        <h1 class="view-title">Welcome</h1>
        <p class="muted">There are no cards yet. Bring your decks over from Anki, or import an .apkg file.</p>
        <button class="pill primary" onclick={() => (app.overlay = { kind: "import" })}>Import cards</button>
      </div>
    {/if}
  </section>

  {#if stats && app.cardCount > 0}
    <section class="grid stage">
      <article use:lift class="card lift today">
        <div class="card-head">
          <span class="title">Today</span>
          {#if stats.today.answered > 0}
            <span class="badge">{fmtNum(stats.today.answered)} studied<span class="extra">· {fmtDuration(stats.today.millis)}</span></span>
          {/if}
        </div>
        <div class="display big">{fmtNum(due)}<small>due</small></div>
        <div class="rows split">
          <div class="row"><i class="dot" style:color="var(--c-new)"></i><span>New</span><b class="num">{fmtNum(deck?.newCount ?? 0)}</b></div>
          <div class="row"><i class="dot" style:color="var(--c-learn)"></i><span>Learning</span><b class="num">{fmtNum(deck?.learnCount ?? 0)}</b></div>
          <div class="row"><i class="dot" style:color="var(--c-review)"></i><span>Review</span><b class="num">{fmtNum(deck?.reviewCount ?? 0)}</b></div>
        </div>
      </article>

      <article use:lift class="card lift streak" bind:clientHeight={streakHeight}>
        <div class="card-head">
          <span class="title">Streak</span>
          {#if stats.streak.current > 0 && !stats.streak.studiedToday}
            <span class="badge warn">Still open today</span>
          {/if}
        </div>
        <div class="streak-top">
          <div class="display big">
            {fmtNum(stats.streak.current)}<small>{stats.streak.current === 1 ? "day" : "days"}</small>
          </div>
          <dl class="figures">
            <div><dd class="num">{fmtNum(stats.streak.longest)}</dd><dt class="label">Longest streak</dt></div>
            <div><dd class="num">{fmtNum(stats.streak.daysStudied)}</dd><dt class="label">Days studied</dt></div>
            <div><dd class="num">{fmtNum(stats.streak.totalReviews)}</dd><dt class="label">Reviews</dt></div>
          </dl>
        </div>
        <!-- only where the box is tall enough to hold it without crowding -->
        {#if streakHeight >= WEEK_FROM}
          <div class="week">
            {#each week as d (d.day)}
              <div class="day" class:done={!!d.count} class:today={d.day === 0} class:ahead={d.count === null}>
                <span class="label">{d.label}</span>
                {#if d.count !== null}
                  <b class="num">{d.count > 0 ? fmtNum(d.count) : "–"}</b>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
        <div class="fill-bottom" class:after-week={streakHeight >= WEEK_FROM}>
          <Heatmap reviews={stats.reviews} nextDayAt={stats.nextDayAt} />
        </div>
      </article>

      <article use:lift class="card lift forecast">
        <div class="card-head">
          <span class="title">Forecast</span>
          <Segmented bind:value={range} options={[{ value: 7, label: "7 d" }, { value: 30, label: "30 d" }]} />
        </div>
        <div class="display">{fmtNum(forecast.tomorrow)}<small>tomorrow</small></div>
        <div class="fill-bottom">
          <Bars values={forecast.values} labels={forecast.labels} tips={forecast.tips} height={118} />
        </div>
      </article>

      <article use:lift class="card lift outline">
        <div class="card-head"><span class="title">Retention</span><span class="label">Month</span></div>
        <div class="display">{fmtPercent(retention[2]?.value ?? null)}</div>
        <div class="rows split">
          {#each retention as r (r.label)}
            <div class="row"><span>{r.label}</span><b class="num">{fmtPercent(r.value, 1)}</b></div>
          {/each}
        </div>
      </article>

      <article use:lift class="card lift">
        <div class="card-head"><span class="title">Cards</span></div>
        <div class="display">{fmtNum(app.cardCount)}</div>
        <div class="meters">
          {#each counts as c (c.label)}
            <div class="meter">
              <span>{c.label}</span>
              <div class="line"><i style:width="{c.share * 100}%"></i></div>
              <b class="num">{fmtNum(c.value)}</b>
            </div>
          {/each}
        </div>
      </article>
    </section>
  {/if}
</div>

<style>
  .home {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(250px, 330px) minmax(0, 1fr);
    gap: 8px;
    padding: 28px 28px 28px 8px;
    min-width: 0;
  }

  /* --- left column ------------------------------------------------------- */
  .hero {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 6px 20px 6px 22px;
    min-width: 0;
    min-height: 0;
  }
  /* Same cut of the serif as the shell's calendar clock. */
  .clock {
    font-family: var(--serif);
    font-size: 48px;
    font-variation-settings: var(--serif-cut);
    font-weight: 340;
    font-feature-settings: "tnum", "lnum";
    line-height: 1;
  }
  .colon {
    margin: 0 2px;
    color: var(--accent);
  }
  /* As in the Accretion Atlas plugin. */
  .greet {
    margin-top: 12px;
    font-family: var(--serif);
    font-size: 30px;
    font-variation-settings: var(--serif-cut);
    font-weight: 380;
    line-height: 1.1;
    letter-spacing: -0.02em;
  }
  /* Where the collection stands against the server; a click syncs. */
  .sync {
    margin-top: 16px;
    max-width: 100%;
    color: var(--muted);
  }
  .sync:hover {
    color: var(--fg);
  }
  .sync .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sync .turn {
    display: grid;
    flex: none;
  }
  .sync .turn.on {
    animation: turn 0.9s linear infinite;
  }
  .sync.failed .turn {
    color: var(--again);
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
  .wheel {
    position: relative;
    flex: 1;
    min-height: 220px;
    overflow: hidden;
    /* fade decks out towards the edges */
    mask-image: linear-gradient(to bottom, transparent, #000 22%, #000 78%, transparent);
  }
  .deck {
    position: absolute;
    left: 0;
    top: 50%;
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    text-align: left;
    transform-origin: left center;
    transform: translateY(calc(-50% + var(--off) * 96px)) scale(calc(1 - var(--dist) * 0.2));
    opacity: calc(1 - var(--dist) * 0.34);
    filter: blur(calc(var(--dist) * 1.6px));
    transition:
      transform 0.42s var(--ease),
      opacity 0.42s var(--ease),
      filter 0.42s var(--ease);
  }
  .deck .name {
    max-width: 100%;
    font-family: var(--serif);
    font-variation-settings: var(--serif-cut);
    font-size: 52px;
    font-weight: 340;
    letter-spacing: -0.025em;
    line-height: 1.08;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .deck .state {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 15px;
    color: var(--muted);
  }
  .rise-late,
  .hero footer {
    animation: rise-in 600ms var(--out-quint) 170ms backwards;
  }
  .hero footer {
    animation-delay: 225ms;
  }
  .hero footer {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .keys {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
  }
  .welcome {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: flex-start;
    gap: 16px;
  }

  /* --- cards ------------------------------------------------------------- */
  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-template-rows: repeat(2, minmax(0, 1fr));
    gap: var(--gap);
    min-width: 0;
    min-height: 0;
  }
  .streak {
    grid-column: span 2;
  }
  /* Each box is a container, so what is on it can go by the box's own width
     and not by the window's: the same box is narrow in three columns and wide
     in two. Container widths count the box without its padding. */
  .card {
    gap: 14px;
    overflow: hidden;
    container-type: inline-size;
  }
  .card-head {
    min-width: 0;
  }
  @container (max-width: 215px) {
    .badge .extra {
      display: none;
    }
  }
  .display {
    margin-top: 8px;
    font-size: clamp(38px, 4.4vw, 54px);
  }
  .display.big {
    font-size: clamp(46px, 5.6vw, 68px);
  }
  .streak-top {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
  }
  .streak-top .display {
    flex: none;
    white-space: nowrap;
  }
  /* The figures behind the streak, in the look of the big number. */
  .figures {
    display: flex;
    /* by the box's width: the gaps close before a label has to be cut */
    gap: clamp(12px, 12cqi - 38px, 40px);
    margin: 0 0 2px;
    text-align: right;
    min-width: 0;
  }
  .figures div {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .figures dd {
    margin: 0;
    font-size: clamp(22px, 2.2vw, 30px);
    font-weight: 300;
    line-height: 1;
    letter-spacing: -0.03em;
  }
  .figures dt {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge.warn {
    color: var(--hard);
    background: color-mix(in oklab, var(--hard) 14%, transparent);
  }
  .fill-bottom {
    margin-top: auto;
    min-width: 0;
  }
  .fill-bottom.after-week {
    margin-top: 4px;
  }
  /* Seven tiles for the running week, sitting on the year below. The row is
     a container: its numbers and the tiles' padding shrink with it, so a
     three-digit day still fits its tile in a narrow box. */
  .week {
    margin-top: auto;
    flex: 0 1 112px;
    min-height: 68px;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 8px;
    container-type: inline-size;
  }
  .day {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-width: 0;
    padding: 12px clamp(6px, 1.8cqi, 14px);
    border-radius: var(--r-inner);
    background: var(--surface-2);
    overflow: hidden;
  }
  .day b {
    font-size: clamp(13px, 4.7cqi, 28px);
    font-weight: 300;
    line-height: 1;
    letter-spacing: -0.03em;
    color: var(--faint);
  }
  .day.done {
    background: color-mix(in oklab, var(--accent) 24%, var(--surface-2));
  }
  .day.done b {
    color: var(--fg);
  }
  .day.today {
    box-shadow: inset 0 0 0 1.5px var(--muted);
  }
  .day.ahead {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .day.ahead .label {
    color: var(--faint);
  }
  .split {
    margin-top: auto;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 0;
    color: var(--muted);
  }
  .row b {
    margin-left: auto;
    font-weight: 500;
    color: var(--fg);
  }
  .meters {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .meter {
    display: grid;
    grid-template-columns: 76px 1fr auto;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--muted);
  }
  .meter b {
    font-weight: 500;
    color: var(--fg);
    min-width: 34px;
    text-align: right;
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
    background: var(--accent);
    transition: width 0.4s var(--ease);
  }

  /* Narrow window: the deck picker sits on top and the page scrolls. Three
     columns need about 235 px per box for what is on them. */
  @media (max-width: 1200px) {
    .home {
      display: flex;
      flex-direction: column;
      gap: 22px;
      overflow-y: auto;
    }
    .hero {
      flex: none;
      gap: 14px;
    }
    /* the head is as wide as the window here: the pill goes beside the clock */
    .intro-head {
      position: relative;
    }
    .sync {
      position: absolute;
      top: 9px;
      right: 0;
      margin-top: 0;
      max-width: calc(100% - 170px);
    }
    .wheel {
      flex: none;
      height: 230px;
    }
    .grid {
      flex: none;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      grid-template-rows: none;
      grid-auto-rows: max-content;
    }
    .card {
      min-height: 260px;
    }
    /* the wide card first, so the others pair up */
    .streak {
      order: -1;
    }
  }
</style>
