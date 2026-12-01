<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import Volume2 from "@lucide/svelte/icons/volume-2";
  import { onMount } from "svelte";

  import CardFrame from "../components/CardFrame.svelte";
  import { api, type CardAction, type Congrats, type PracticeCard, type StudyCard } from "../lib/api";
  import { app, attempt, findDeck, learnMoreOf, playFiles, practise, refresh, toast } from "../lib/app.svelte";
  import { fmtDuration, fmtNum } from "../lib/format";
  import { pushKeys } from "../lib/keys";

  let { onleave }: { onleave: () => void } = $props();

  const TYPE_SLOT = '<div id="kioku-typeans"></div>';
  const RATINGS = [
    { n: 1, label: "Again", color: "var(--again)" },
    { n: 2, label: "Hard", color: "var(--hard)" },
    { n: 3, label: "Good", color: "var(--good)" },
    { n: 4, label: "Easy", color: "var(--easy)" },
  ];

  /** Free practice: the cards come from a fixed list and are never rated. */
  const practice = app.practice !== null;
  /** Cards of the round still to come; the first one is on screen. */
  const queue = [...(app.practice ?? [])];
  const total = queue.length;
  /** Cards gone through so far, newest last, for stepping back. */
  const trail: { id: number; known: boolean; firstMiss: boolean }[] = [];
  const missed = new Set<number>();
  let missedCount = $state(0);

  let card = $state<StudyCard | PracticeCard | null>(null);
  /** The card with its scheduling; null in free practice. */
  const sched = $derived(card && "queue" in card ? card : null);
  let revealed = $state(false);
  let answerHtml = $state("");
  let typed = "";
  let shownAt = 0;
  let busy = $state(false);
  let loading = $state(true);
  let congrats = $state<Congrats | null>(null);
  /** Cards rated in this session, for the progress line and the summary. */
  let done = $state(0);
  let startedAt = Date.now();

  const remaining = $derived(sched ? sched.counts.new + sched.counts.learning + sched.counts.review : 0);
  const progress = $derived(practice ? done / total : done + remaining > 0 ? done / (done + remaining) : 1);

  function files(list: (string | null)[]): string[] {
    return list.filter((f): f is string => f !== null);
  }

  const nextPractice = async () => (queue.length > 0 ? api.practiceCard(queue[0]) : null);

  async function load() {
    const next = await attempt(() => (practice ? nextPractice() : api.nextCard()));
    if (next === undefined) {
      loading = false;
      return;
    }
    card = next;
    revealed = false;
    answerHtml = "";
    typed = "";
    shownAt = Date.now();
    loading = false;
    if (next) {
      congrats = null;
      if (next.autoplay) playFiles(files(next.questionAudio));
    } else if (!practice && app.studyQueue.length > 0) {
      // this deck is through; the session goes on with the next chosen one
      const deck = app.studyQueue.shift()!;
      app.studyDeck = deck;
      loading = true;
      await attempt(() => api.startStudy(deck.id));
      await load();
    } else {
      void api.stopAudio();
      congrats = practice ? null : ((await attempt(() => api.congrats())) ?? null);
      // fresh counts, to know whether more new cards are waiting
      if (!practice) await attempt(refresh);
    }
  }

  async function reveal() {
    if (!card || revealed || busy) return;
    let html = card.answer;
    if (card.typesAnswer) {
      const comparison = (await attempt(() => api.compareTyped(typed))) ?? "";
      html = html.replace(TYPE_SLOT, `<div id="kioku-typeans">${comparison}</div>`);
    }
    answerHtml = html;
    revealed = true;
    if (card.autoplay) playFiles(files(card.answerAudio));
  }

  async function rate(rating: number) {
    if (!card || !revealed || busy) return;
    busy = true;
    if (!sched) {
      settle(rating > 1);
    } else {
      const taken = Math.min(Date.now() - shownAt, sched.maxAnswerSecs * 1000);
      try {
        await api.answerCard(card.cardId, rating, taken);
        done += 1;
      } catch (err) {
        toast(String(err), "error");
      }
    }
    await load();
    busy = false;
  }

  /** Free practice: a known card is done, any other comes back a few cards later. */
  function settle(known: boolean) {
    const id = queue.shift();
    if (id === undefined) return;
    const firstMiss = !known && !missed.has(id);
    if (known) {
      done += 1;
    } else {
      missed.add(id);
      queue.splice(Math.min(queue.length, 3 + Math.floor(Math.random() * 3)), 0, id);
    }
    missedCount = missed.size;
    trail.push({ id, known, firstMiss });
  }

  /** Free practice: bring the previous card back. */
  function stepBack(): boolean {
    const last = trail.pop();
    if (!last) return false;
    if (last.known) done -= 1;
    else queue.splice(queue.indexOf(last.id), 1);
    if (last.firstMiss) missed.delete(last.id);
    missedCount = missed.size;
    queue.unshift(last.id);
    return true;
  }

  async function act(action: CardAction, message: string) {
    // burying and pausing change what is due, so not while practising
    if (!card || busy || practice) return;
    busy = true;
    if ((await attempt(() => api.actOnCurrent(action))) !== undefined) toast(message);
    await load();
    busy = false;
  }

  async function undo() {
    if (busy) return;
    busy = true;
    if (practice) {
      // never the collection's undo: that would take back a real answer
      if (stepBack()) await load();
      busy = false;
      return;
    }
    const state = await attempt(() => api.undo());
    if (state) {
      toast(`Undone: ${state.operation}`);
      done = Math.max(0, done - 1);
      await load();
    }
    busy = false;
  }

  function replay() {
    if (!card) return;
    const list = revealed ? card.answerAudio : card.questionAudio;
    playFiles(files(list.length ? list : card.questionAudio));
  }

  function playOne(side: "q" | "a", idx: number) {
    const file = (side === "q" ? card?.questionAudio : card?.answerAudio)?.[idx];
    if (file) playFiles([file]);
  }

  function edit() {
    if (!card) return;
    app.overlay = { kind: "edit", noteId: card.noteId, onDone: () => void load() };
  }

  async function flag(n: number) {
    if (!card) return;
    const value = card.flag === n ? 0 : n;
    if ((await attempt(() => api.setFlag([card!.cardId], value))) !== undefined) card.flag = value;
  }

  async function unbury() {
    if (!app.studyDeck) return;
    await attempt(() => api.unburyDeck(app.studyDeck!.id));
    await load();
  }

  /** The deck the session was started on: the folder, if subdecks of it were chosen. */
  const origin = $derived.by(() => {
    const deck = app.studyFrom ?? app.studyDeck;
    return deck ? findDeck(deck.id) : undefined;
  });
  /** Nothing left today, but there are new cards for another round. */
  const more = $derived(!practice && !card && !loading && !!congrats && (origin?.newWaiting ?? 0) > 0);

  function moreNew() {
    if (more && origin) learnMoreOf(origin);
  }

  function another() {
    void api.stopAudio();
    void practise(app.studyDeck, app.practiceScope);
  }

  function leave() {
    void api.stopAudio();
    void refresh();
    onleave();
  }

  onMount(() => {
    const off = pushKeys((k) => {
      if (k.key === "Escape") {
        leave();
        return true;
      }
      if (k.ctrl && !k.alt && k.key.toLowerCase() === "z") {
        void undo();
        return true;
      }
      if (k.ctrl && !k.alt && ["1", "2", "3", "4"].includes(k.key)) {
        void flag(Number(k.key));
        return true;
      }
      if (k.ctrl || k.alt) return false;
      // While typing an answer only Enter is a command.
      if (k.typing) {
        if (k.key === "Enter") {
          void reveal();
          return true;
        }
        return false;
      }
      switch (k.key) {
        case "Space":
        case "Enter":
          if (!card) leave();
          else if (revealed) void rate(3);
          else void reveal();
          return true;
        case "1":
        case "2":
        case "3":
        case "4":
          if (revealed) void rate(Number(k.key));
          return true;
        case "u":
          void undo();
          return true;
        case "n":
          if (!practice || card || loading) return false;
          another();
          return true;
        case "m":
          if (!more) return false;
          moreNew();
          return true;
        case "r":
          replay();
          return true;
        case "e":
          edit();
          return true;
        case "-":
          void act("bury_card", "Card buried until tomorrow");
          return true;
        case "=":
          void act("bury_note", "Note buried until tomorrow");
          return true;
        case "@":
          void act("suspend_card", "Card suspended");
          return true;
        case "!":
          void act("suspend_note", "Note suspended");
          return true;
      }
      return false;
    });

    void (async () => {
      if (app.studyDeck && !practice) await attempt(() => api.startStudy(app.studyDeck!.id));
      await load();
    })();
    return off;
  });
</script>

<div class="study">
  <header>
    <button class="icon-btn" aria-label="Back" title="Back (Esc)" onclick={leave}>
      <ArrowLeft size={18} strokeWidth={1.75} />
    </button>
    <div class="where">
      <span class="label">{practice ? "Free practice · not rated" : "Study"}</span>
      <span class="deckname">{(card?.deckName ?? app.studyDeck?.name ?? (practice ? "All decks" : "")).replaceAll("::", " › ")}</span>
    </div>

    {#if card}
      <div class="counts num">
        {#if sched}
          <span class:on={sched.queue === "new"} style:--c="var(--c-new)"><i class="dot"></i>{fmtNum(sched.counts.new)}</span>
          <span class:on={sched.queue === "learning"} style:--c="var(--c-learn)"><i class="dot"></i>{fmtNum(sched.counts.learning)}</span>
          <span class:on={sched.queue === "review"} style:--c="var(--c-review)"><i class="dot"></i>{fmtNum(sched.counts.review)}</span>
        {:else}
          <span class="on">{fmtNum(Math.min(done + 1, total))} / {fmtNum(total)}</span>
        {/if}
      </div>
      <div class="tools">
        {#if card.flag > 0}<span class="flag" style:--c="var(--{['again', 'hard', 'good', 'easy'][card.flag - 1] ?? 'again'})"></span>{/if}
        {#if card.questionAudio.length + card.answerAudio.length > 0}
          <button class="icon-btn bare" aria-label="Replay audio" title="Audio (r)" onclick={replay}><Volume2 size={17} strokeWidth={1.75} /></button>
        {/if}
        <button class="icon-btn bare" aria-label="Edit" title="Edit (e)" onclick={edit}><Pencil size={16} strokeWidth={1.75} /></button>
        <button class="icon-btn bare" aria-label={practice ? "Previous card" : "Undo"} title="{practice ? 'Previous card' : 'Undo'} (u)" onclick={undo}><Undo2 size={17} strokeWidth={1.75} /></button>
      </div>
    {/if}
  </header>

  <div class="progress"><i style:width="{progress * 100}%"></i></div>

  {#if card}
    <main class="stage">
      <div class="sheet">
        <CardFrame
          html={revealed ? answerHtml : card.question}
          css={card.css}
          templateIdx={card.templateIdx}
          side={revealed ? "answer" : "question"}
          onaudio={playOne}
          ontyped={(v) => (typed = v)}
        />
      </div>
    </main>

    <footer>
      {#if !revealed}
        <button class="pill primary show" onclick={reveal}>Show answer <kbd>␣</kbd></button>
      {:else if sched}
        <div class="ratings">
          {#each RATINGS as r (r.n)}
            <button class="rating" class:default={r.n === 3} disabled={busy} style:--c={r.color} onclick={() => rate(r.n)}>
              <span class="ivl num">{sched.intervals[r.n - 1]}</span>
              <span class="name"><i class="dot"></i>{r.label}</span>
              <kbd>{r.n}</kbd>
            </button>
          {/each}
        </div>
      {:else}
        <div class="ratings two">
          <button class="rating" disabled={busy} style:--c="var(--again)" onclick={() => rate(1)}>
            <span class="ivl">Comes back soon</span>
            <span class="name"><i class="dot"></i>Again</span>
            <kbd>1</kbd>
          </button>
          <button class="rating default" disabled={busy} style:--c="var(--good)" onclick={() => rate(3)}>
            <span class="ivl">Next</span>
            <span class="name"><i class="dot"></i>Knew it</span>
            <kbd>␣</kbd>
          </button>
        </div>
      {/if}
    </footer>
  {:else if !loading}
    <main class="stage done rise">
      <div class="display">{fmtNum(done)}<small>{done === 1 ? "card" : "cards"}</small></div>
      <h1 class="view-title">{practice ? "Once through." : done > 0 ? "Done." : "Nothing left due."}</h1>
      <p class="muted">
        {#if practice}
          Gone through in {fmtDuration(Date.now() - startedAt)},
          {missedCount === 0 ? "all" : `${fmtNum(total - missedCount)} of them`} known at the first try. The scheduling
          has not changed.
        {:else if done > 0}Worked through in {fmtDuration(Date.now() - startedAt)}.{/if}
        {#if congrats && congrats.learnRemaining > 0}
          {congrats.learnRemaining === 1 ? "One learning card comes" : `${congrats.learnRemaining} learning cards come`}
          back in {fmtDuration(congrats.secsUntilNextLearn * 1000)}.
        {/if}
      </p>
      <div class="actions">
        <button class="pill primary" onclick={leave}>Back <kbd>↵</kbd></button>
        {#if more}
          <button class="pill ghost" onclick={moreNew}>More new cards <kbd>m</kbd></button>
        {/if}
        {#if congrats?.haveBuried}
          <button class="pill ghost" onclick={unbury}>Bring back buried cards</button>
        {/if}
        {#if practice}
          <button class="pill ghost" onclick={another}>Another round <kbd>n</kbd></button>
        {:else if done > 0}
          <button class="pill ghost" onclick={undo}>Undo last <kbd>u</kbd></button>
        {/if}
      </div>
    </main>
  {/if}
</div>

<style>
  .study {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 22px 28px 26px;
    gap: 16px;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 40px;
  }
  .where {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    margin-right: auto;
  }
  .deckname {
    font-size: 15px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .counts {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: var(--r-pill);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .counts span {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding: 0 12px;
    border-radius: var(--r-pill);
    font-size: 13px;
    font-weight: 500;
    color: var(--muted);
  }
  .counts .dot {
    color: var(--c);
  }
  .counts span.on {
    background: var(--surface-2);
    color: var(--fg);
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .flag {
    width: 8px;
    height: 8px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--c);
  }
  .progress {
    height: 2px;
    border-radius: 2px;
    background: var(--surface-2);
    flex: none;
  }
  .progress i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    transition: width 0.4s var(--ease);
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: flex;
    justify-content: center;
  }
  .sheet {
    width: min(100%, 900px);
    height: 100%;
    border-radius: var(--r-card);
    background: var(--surface);
    overflow: hidden;
  }
  footer {
    flex: none;
    display: flex;
    justify-content: center;
    min-height: 64px;
    align-items: flex-end;
  }
  .show {
    height: 52px;
    padding: 0 30px;
    font-size: 15px;
  }
  .ratings {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
    width: min(100%, 900px);
  }
  .ratings.two {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    width: min(100%, 446px);
  }
  .rating {
    display: grid;
    grid-template-columns: 1fr auto;
    grid-template-rows: auto auto;
    align-items: center;
    column-gap: 10px;
    row-gap: 2px;
    padding: 10px 14px 11px 18px;
    border-radius: 22px;
    background: var(--surface);
    text-align: left;
    transition:
      background 0.15s var(--ease),
      opacity 0.15s;
  }
  .rating:hover {
    background: var(--surface-2);
  }
  .rating.default {
    background: var(--surface-2);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .rating.default:hover {
    background: var(--surface-3);
  }
  .rating:disabled {
    opacity: 0.5;
  }
  .ivl {
    grid-column: 1;
    font-family: var(--font);
    font-weight: 600;
    font-size: 10.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .name {
    grid-column: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 15px;
    font-weight: 500;
  }
  .name .dot {
    color: var(--c);
  }
  .rating kbd {
    grid-column: 2;
    grid-row: 1 / span 2;
  }
  .done {
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    text-align: center;
  }
  .done .display {
    font-size: 84px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    margin-top: 14px;
  }
</style>
