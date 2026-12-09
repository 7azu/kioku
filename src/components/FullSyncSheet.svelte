<script lang="ts">
  import { api } from "../lib/api";
  import { app, attempt, loadSyncInfo, refresh, toast } from "../lib/app.svelte";
  import Modal from "./Modal.svelte";

  let { uploadOk, downloadOk }: { uploadOk: boolean; downloadOk: boolean } = $props();

  let busy = $state<"up" | "down" | null>(null);
  const close = () => {
    if (!busy) app.overlay = null;
  };

  async function run(upload: boolean) {
    if (busy || (upload ? !uploadOk : !downloadOk)) return;
    busy = upload ? "up" : "down";
    app.sync.busy = true;
    const ok = await attempt(async () => {
      await api.syncFull(upload);
      return true;
    });
    app.sync.busy = false;
    busy = null;
    await loadSyncInfo();
    if (ok) {
      app.sync.error = null;
      app.overlay = null;
      toast(upload ? "Collection uploaded" : "Collection downloaded");
      await attempt(refresh);
    }
  }

  function onkey(k: { key: string }) {
    if (k.key === "u") return (void run(true), true);
    if (k.key === "d") return (void run(false), true);
    return false;
  }
</script>

<Modal onclose={close} width={480} {onkey}>
  <div class="body">
    <h2 class="title">One side has to replace the other</h2>
    <p class="muted">
      On the first sync, or when the structure of the collection has changed (a note type, say), the two sides cannot
      be merged. Choose which collection counts.
    </p>
    <div class="choices">
      <button class="choice" disabled={!uploadOk || busy !== null} onclick={() => run(true)}>
        <span class="strong">{busy === "up" ? "Uploading …" : "Upload"} <kbd>u</kbd></span>
        <span class="muted small">This collection replaces the one on the server.</span>
      </button>
      <button class="choice" disabled={!downloadOk || busy !== null} onclick={() => run(false)}>
        <span class="strong">{busy === "down" ? "Downloading …" : "Download"} <kbd>d</kbd></span>
        <span class="muted small">The collection from the server replaces this one. A backup is made first.</span>
      </button>
    </div>
    {#if !uploadOk}
      <p class="muted small">There are no cards here, so only downloading is possible.</p>
    {:else if !downloadOk}
      <p class="muted small">There are no cards on the server, so only uploading is possible.</p>
    {/if}
    <div class="actions">
      <button class="pill ghost" disabled={busy !== null} onclick={close}>Cancel <kbd>Esc</kbd></button>
    </div>
  </div>
</Modal>

<style>
  .body {
    padding: 26px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .title {
    font-size: 18px;
  }
  .choices {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-top: 10px;
  }
  .choice {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 16px;
    border-radius: var(--r-card, 18px);
    background: var(--surface-2);
    text-align: left;
  }
  .choice:not(:disabled):hover {
    background: var(--surface-3);
  }
  .choice:disabled {
    opacity: 0.45;
  }
  .strong {
    font-weight: 550;
  }
  .small {
    font-size: 12.5px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 12px;
  }
</style>
