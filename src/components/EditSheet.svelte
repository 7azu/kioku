<script lang="ts">
  import { onMount } from "svelte";

  import { api, type NoteView } from "../lib/api";
  import { app, attempt, toast } from "../lib/app.svelte";
  import Modal from "./Modal.svelte";
  import NoteFields from "./NoteFields.svelte";

  let { noteId, onDone }: { noteId: number; onDone?: () => void } = $props();

  let note = $state<NoteView | null>(null);
  let fields = $state<string[]>([]);
  let tags = $state("");
  let original = "";
  let busy = false;

  const snapshot = () => JSON.stringify([fields, tags.trim().split(/\s+/).filter(Boolean)]);

  /** Closing keeps what was typed, as in Anki: edits are never silently lost. */
  async function finish() {
    if (busy) return;
    if (note && snapshot() !== original) {
      busy = true;
      const ok = await attempt(async () => {
        await api.updateNote({
          id: note!.id,
          notetypeId: note!.notetypeId,
          fields: $state.snapshot(fields),
          tags: tags.trim().split(/\s+/).filter(Boolean),
        });
        return true;
      });
      busy = false;
      if (!ok) return;
      toast("Note saved");
      onDone?.();
    }
    app.overlay = null;
  }

  onMount(async () => {
    const loaded = await attempt(() => api.getNote(noteId));
    if (!loaded) return void (app.overlay = null);
    fields = [...loaded.fields];
    tags = loaded.tags.join(" ");
    note = loaded;
    original = snapshot();
  });
</script>

<Modal onclose={finish} width={720} onkey={(k) => (k.ctrl && k.key === "Enter" ? (void finish(), true) : false)}>
  {#if note}
    <div class="body scroll">
      <div class="head">
        <div>
          <span class="label">{note.notetypeName}</span>
          <h2 class="title">Edit note</h2>
        </div>
        <button class="pill primary" onclick={finish}>Done <kbd>Ctrl ↵</kbd></button>
      </div>
      <NoteFields {note} bind:fields bind:tags />
    </div>
  {/if}
</Modal>

<style>
  .body {
    padding: 26px 28px 28px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .title {
    font-size: 22px;
    font-weight: 450;
    letter-spacing: -0.02em;
    margin-top: 2px;
  }
</style>
