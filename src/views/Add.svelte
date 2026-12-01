<script lang="ts">
  import { onMount } from "svelte";

  import NoteFields from "../components/NoteFields.svelte";
  import { api, type DeckName, type FieldsCheck, type NotetypeName, type NoteView } from "../lib/api";
  import { app, attempt, refresh, toast } from "../lib/app.svelte";
  import { pushKeys } from "../lib/keys";

  let decks = $state<DeckName[]>([]);
  let notetypes = $state<NotetypeName[]>([]);
  let deckId = $state(0);
  let notetypeId = $state(0);
  let note = $state<NoteView | null>(null);
  let fields = $state<string[]>([]);
  let tags = $state("");
  let check = $state<FieldsCheck>("empty");
  let added = $state(0);
  let busy = false;
  let editor = $state<ReturnType<typeof NoteFields>>();

  const HINTS: Record<FieldsCheck, string> = {
    ok: "",
    empty: "",
    duplicate: "Another note already has this first field.",
    missing_cloze: "A cloze is missing. Select text and press Ctrl ⇧ C.",
    notetype_not_cloze: "Clozes only work with a cloze note type.",
    field_not_cloze: "The cloze is in a field that does not show clozes.",
  };

  const input = () => ({
    id: 0,
    notetypeId,
    fields: $state.snapshot(fields),
    tags: tags.trim().split(/\s+/).filter(Boolean),
  });

  async function loadType(id: number) {
    const blank = await attempt(() => api.newNote(id));
    if (!blank) return;
    // keep what was typed when the new type has the same number of fields
    const keep = note && fields.length === blank.fields.length ? fields : [...blank.fields];
    fields = [...keep];
    note = { ...blank, fields: [...keep] };
  }

  $effect(() => {
    if (notetypeId && notetypeId !== note?.notetypeId) void loadType(notetypeId);
  });

  // Check the note a moment after typing stops.
  $effect(() => {
    void fields.join("\u0000");
    if (!note) return;
    const timer = setTimeout(async () => {
      check = (await api.checkNote(input()).catch(() => "ok" as FieldsCheck)) ?? "ok";
    }, 250);
    return () => clearTimeout(timer);
  });

  async function add() {
    if (!note || busy) return;
    if (!fields[0]?.trim()) {
      toast("The first field is empty.", "error");
      return;
    }
    busy = true;
    const id = await attempt(() => api.addNote(input(), deckId));
    busy = false;
    if (id === undefined) return;
    added += 1;
    toast("Card added");
    const next = note.fieldInfo.map((info, i) => (info.sticky ? fields[i] : ""));
    editor?.setFields(next);
    editor?.focusFirst();
    void refresh();
  }

  onMount(() => {
    const off = pushKeys((k) => {
      if (k.ctrl && k.key === "Enter") {
        void add();
        return true;
      }
      // with no field active: start writing
      if (!k.typing && !k.ctrl && !k.alt && (k.key === "Enter" || k.key === "i" || k.key === "a")) {
        editor?.focusFirst();
        return true;
      }
      return false;
    });
    void (async () => {
      const [d, n, defaults] = await Promise.all([
        attempt(() => api.deckNames()),
        attempt(() => api.notetypeNames()),
        attempt(() => api.addingDefaults()),
      ]);
      decks = d ?? [];
      notetypes = n ?? [];
      deckId = decks.some((x) => x.id === defaults?.deckId) ? defaults!.deckId : (decks[0]?.id ?? 1);
      notetypeId = defaults?.notetypeId ?? notetypes[0]?.id ?? 0;
    })();
    return off;
  });

  // Put the cursor into the first field, unless the view is only being
  // passed through with Tab: a focused field would swallow the next Tab.
  $effect(() => {
    if (note && !app.tabbing) queueMicrotask(() => editor?.focusFirst());
  });
</script>

<div class="view">
  <div class="view-head">
    <div>
      <span class="label">{added > 0 ? `${added} in this session` : "Add"}</span>
      <h1 class="view-title">New card</h1>
    </div>
    <button class="pill primary" onclick={add}>Add <kbd>Ctrl ↵</kbd></button>
  </div>

  <div class="form scroll stage">
    <div class="pick">
      <label>
        <span class="label">Deck</span>
        <select class="field" bind:value={deckId}>
          {#each decks as d (d.id)}<option value={d.id}>{d.name.replaceAll("::", " › ")}</option>{/each}
        </select>
      </label>
      <label>
        <span class="label">Note type</span>
        <select class="field" bind:value={notetypeId}>
          {#each notetypes as n (n.id)}<option value={n.id}>{n.name}</option>{/each}
        </select>
      </label>
    </div>

    {#if note}
      {#key note.notetypeId}
        <NoteFields bind:this={editor} {note} bind:fields bind:tags />
      {/key}
    {/if}
    {#if HINTS[check]}<p class="hint">{HINTS[check]}</p>{/if}
  </div>
</div>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    width: min(100%, 760px);
    padding-bottom: 20px;
  }
  .pick {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .hint {
    padding: 0 18px;
    font-size: 13px;
    color: var(--hard);
  }
</style>
