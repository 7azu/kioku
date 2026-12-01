<script lang="ts">
  import { onMount } from "svelte";

  import { api, type DeckLimit, type DeckOptions } from "../lib/api";
  import { app, attempt, refresh, toast } from "../lib/app.svelte";
  import Modal from "./Modal.svelte";

  let { deckId }: { deckId: number } = $props();

  let o = $state<DeckOptions | null>(null);
  let learnSteps = $state("");
  let relearnSteps = $state("");
  let retention = $state(90);
  // What this deck lets through per day. A deck without a number of its own
  // goes by its preset; a number typed here is the deck's own.
  let dayNew = $state(0);
  let dayReviews = $state(0);
  /** The direct subdecks with their daily new cards, and those numbers as they were loaded. */
  let subdecks = $state<DeckLimit[]>([]);
  let loadedSubdecks: number[] = [];
  /** The folder lets through exactly what its decks add up to, and goes on doing so while they change. */
  let sums = false;

  const whole = (n: unknown, fallback: number) =>
    typeof n === "number" && Number.isFinite(n) ? Math.max(0, Math.round(n)) : fallback;

  function subdeckChanged() {
    if (sums) dayNew = subdecks.reduce((sum, d) => sum + whole(d.newPerDay, 0), 0);
  }
  let busy = $state(false);

  const close = () => (app.overlay = null);

  // Steps are edited as text: "1 10" or "1m 10m 1d".
  function parseSteps(text: string): number[] | null {
    const out: number[] = [];
    for (const part of text.split(/[\s,;]+/).filter(Boolean)) {
      const m = /^(\d+(?:[.,]\d+)?)(s|m|h|d|min|std|t)?$/i.exec(part);
      if (!m) return null;
      const value = Number(m[1].replace(",", "."));
      const unit = (m[2] ?? "m").toLowerCase();
      const factor = unit === "s" ? 1 / 60 : unit === "h" || unit === "std" ? 60 : unit === "d" || unit === "t" ? 1440 : 1;
      if (value <= 0) return null;
      out.push(value * factor);
    }
    return out;
  }

  function showSteps(steps: number[]): string {
    return steps
      .map((m) => {
        if (m >= 1440 && m % 1440 === 0) return `${m / 1440}d`;
        if (m >= 60 && m % 60 === 0) return `${m / 60}h`;
        if (m < 1) return `${Math.round(m * 60)}s`;
        return `${Number(m.toFixed(2))}m`;
      })
      .join(" ");
  }

  async function save() {
    if (!o || busy) return;
    const learn = parseSteps(learnSteps);
    const relearn = parseSteps(relearnSteps);
    if (!learn || !relearn) {
      toast("Please give the steps as times, for example “1m 10m 1d”.", "error");
      return;
    }
    busy = true;
    const ok = await attempt(async () => {
      const values = $state.snapshot(o!);
      // a number of its own only where it differs from the preset, or the deck had one already
      const own = (typed: unknown, preset: number, had: number | null) => {
        const n = whole(typed, preset);
        return had === null && n === preset ? null : n;
      };
      for (const [i, d] of $state.snapshot(subdecks).entries()) {
        const n = whole(d.newPerDay, loadedSubdecks[i]);
        if (n !== loadedSubdecks[i]) await api.setNewLimit(d.deckId, n);
      }
      await api.setDeckOptions({
        ...values,
        deckNewLimit: own(dayNew, values.newPerDay, values.deckNewLimit),
        deckReviewLimit: own(dayReviews, values.reviewsPerDay, values.deckReviewLimit),
        maxIntervalDays: whole(values.maxIntervalDays, 36500),
        leechThreshold: Math.max(1, whole(values.leechThreshold, 8)),
        learnSteps: learn,
        relearnSteps: relearn,
        desiredRetention: retention / 100,
      });
      return true;
    });
    busy = false;
    if (ok) {
      await attempt(refresh);
      toast("Settings saved");
      close();
    }
  }

  onMount(async () => {
    const loaded = await attempt(() => api.deckOptions(deckId));
    if (!loaded) return close();
    o = loaded;
    learnSteps = showSteps(loaded.learnSteps);
    relearnSteps = showSteps(loaded.relearnSteps);
    retention = Math.round(loaded.desiredRetention * 100);
    dayNew = loaded.deckNewLimit ?? loaded.newPerDay;
    dayReviews = loaded.deckReviewLimit ?? loaded.reviewsPerDay;
    subdecks = (await attempt(() => api.subdeckLimits(deckId))) ?? [];
    loadedSubdecks = subdecks.map((d) => d.newPerDay);
    sums = subdecks.length > 0 && dayNew === loadedSubdecks.reduce((a, b) => a + b, 0);
  });
</script>

<Modal
  onclose={close}
  width={600}
  onkey={(k) => (k.ctrl && k.key === "Enter" ? (void save(), true) : false)}
>
  {#if o}
    <div class="body scroll">
      <div>
        <span class="label">Deck settings</span>
        <h2 class="view-title">{o.deckName.split("::").at(-1)}</h2>
      </div>

      <section>
        <h3 class="label">Per day</h3>
        <div class="pair">
          <label><span>New cards</span><input class="field num" type="number" min="0" max="9999" bind:value={dayNew} oninput={() => (sums = false)} /></label>
          <label><span>Reviews at most</span><input class="field num" type="number" min="0" max="9999" bind:value={dayReviews} /></label>
        </div>
        <p class="muted small">
          {#if subdecks.length > 0}
            The most “{o.deckName.split("::").at(-1)}” hands out in a day, all its decks together. Each deck has its
            own number:
          {:else}
            For this deck alone; other decks keep their numbers.
          {/if}
        </p>
        {#if subdecks.length > 0}
          <div class="subdecks">
            {#each subdecks as d (d.deckId)}
              <label class="subdeck">
                <span>{d.name}</span>
                <input class="field num" type="number" min="0" max="9999" bind:value={d.newPerDay} oninput={subdeckChanged} />
              </label>
            {/each}
          </div>
        {/if}
      </section>

      <section>
        <h3 class="label">Scheduling</h3>
        {#if o.presetUseCount > 1}
          <p class="muted small first">
            From here on the settings belong to the preset “{o.presetName}”, shared by {o.presetUseCount} decks.
          </p>
        {/if}
        <label class="toggle">
          <span>
            <b>FSRS</b>
            <small class="muted">Modern scheduling algorithm. Applies to all decks.</small>
          </span>
          <input type="checkbox" class="switch" bind:checked={o.fsrs} />
        </label>
        <label class="slider" class:off={!o.fsrs}>
          <span>Desired retention <b class="num">{retention} %</b></span>
          <input type="range" min="70" max="99" step="1" bind:value={retention} disabled={!o.fsrs} />
          <small class="muted">Higher means remembered more surely, but a lot more reviews.</small>
        </label>
        <div class="pair">
          <label><span>Learning steps</span><input class="field" bind:value={learnSteps} spellcheck="false" /></label>
          <label><span>Steps after forgetting</span><input class="field" bind:value={relearnSteps} spellcheck="false" /></label>
        </div>
        <div class="pair">
          <label><span>Longest interval (days)</span><input class="field num" type="number" min="1" max="36500" bind:value={o.maxIntervalDays} /></label>
          <label><span>Leech after (lapses)</span><input class="field num" type="number" min="1" max="99" bind:value={o.leechThreshold} /></label>
        </div>
      </section>

      <section>
        <h3 class="label">Behaviour</h3>
        <label class="toggle">
          <span><b>New cards in random order</b><small class="muted">From each deck at random, not in the order they were added. A session goes by the deck it is started on.</small></span>
          <input type="checkbox" class="switch" bind:checked={o.randomNew} />
        </label>
        <label class="toggle"><span><b>Play audio automatically</b></span><input type="checkbox" class="switch" bind:checked={o.autoplay} /></label>
        <label class="toggle">
          <span><b>Bury new siblings</b><small class="muted">Other cards of the same note wait until the next day.</small></span>
          <input type="checkbox" class="switch" bind:checked={o.buryNew} />
        </label>
        <label class="toggle">
          <span><b>Bury siblings of reviews</b></span>
          <input type="checkbox" class="switch" bind:checked={o.buryReviews} />
        </label>
        <div class="toggle">
          <span><b>Reverse cards</b><small class="muted">Study this deck the other way round as well, in a deck of its own.</small></span>
          <button class="pill small ghost" onclick={() => (app.overlay = { kind: "reverse", deckId })}>Set up …</button>
        </div>
      </section>
    </div>
    <div class="foot">
      <button class="pill ghost" onclick={close}>Cancel <kbd>Esc</kbd></button>
      <button class="pill primary" disabled={busy} onclick={save}>Save <kbd>Ctrl ↵</kbd></button>
    </div>
  {/if}
</Modal>

<style>
  .body {
    padding: 30px 32px 22px;
    display: flex;
    flex-direction: column;
    gap: 26px;
  }
  .view-title {
    font-size: 34px;
    margin-top: 4px;
  }
  .small {
    font-size: 12.5px;
    margin-top: 6px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .small.first {
    margin-top: -4px;
  }
  /* the folder's decks, each with its daily new cards */
  .subdecks {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  label.subdeck {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding-left: 2px;
    color: var(--fg);
  }
  .subdeck span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .subdeck .field {
    flex: none;
    width: 96px;
    height: 38px;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 13px;
    color: var(--muted);
  }
  .toggle {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    cursor: pointer;
  }
  div.toggle {
    display: flex;
    font-size: 13px;
    color: var(--muted);
    cursor: default;
  }
  .toggle span {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .toggle b,
  .slider b {
    font-weight: 500;
    color: var(--fg);
  }
  small {
    font-size: 12px;
  }
  .slider span {
    display: flex;
    justify-content: space-between;
  }
  .slider.off {
    opacity: 0.45;
  }
  input[type="range"] {
    appearance: none;
    height: 2px;
    border-radius: 2px;
    background: var(--surface-3);
    margin: 8px 0 4px;
  }
  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--accent);
    cursor: pointer;
  }
  .switch {
    appearance: none;
    flex: none;
    width: 38px;
    height: 22px;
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
    width: 16px;
    height: 16px;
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
    transform: translateX(16px);
    background: var(--on-accent);
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 16px 32px 24px;
    border-top: 1px solid var(--line);
  }
</style>
