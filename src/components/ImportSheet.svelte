<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";

  import { api, type AnkiProfile } from "../lib/api";
  import { app, attempt, fail, refresh, toast } from "../lib/app.svelte";
  import { fmtBytes, fmtNum } from "../lib/format";
  import Modal from "./Modal.svelte";

  let profiles = $state<AnkiProfile[]>([]);
  let keepProgress = $state(true);
  let result = $state("");
  const busy = $derived(app.importing);

  const close = () => {
    if (!busy) app.overlay = null;
  };

  async function importFile() {
    const path = await open({
      title: "Import deck",
      multiple: false,
      filters: [{ name: "Anki deck", extensions: ["apkg"] }],
    });
    if (typeof path !== "string") return;
    app.importing = "Importing …";
    result = "";
    try {
      const s = await api.importPackage(path, keepProgress);
      await refresh();
      result =
        s.new > 0 || s.updated > 0
          ? `${fmtNum(s.new)} new notes, ${fmtNum(s.updated)} updated${s.duplicate ? `, ${fmtNum(s.duplicate)} already there` : ""}.`
          : "All notes from this file were already there.";
    } catch (err) {
      fail(err);
    }
    app.importing = "";
  }

  function adopt(profile: AnkiProfile) {
    const replace = app.cardCount > 0;
    const run = async () => {
      app.importing = `Taking over “${profile.name}” …`;
      app.overlay = { kind: "import" };
      try {
        const copied = await api.adoptAnkiProfile(profile.path);
        await refresh();
        toast(`Profile taken over, ${fmtNum(copied)} media files copied`);
        app.overlay = null;
      } catch (err) {
        fail(err);
      }
      app.importing = "";
    };
    if (!replace) return void run();
    app.overlay = {
      kind: "confirm",
      title: "Replace collection?",
      text: `Your current ${fmtNum(app.cardCount)} cards will be replaced by the Anki profile “${profile.name}”. The old collection is kept as a backup in the “backups” folder.`,
      action: "Replace",
      danger: true,
      run,
    };
  }

  onMount(async () => {
    profiles = (await attempt(() => api.ankiProfiles())) ?? [];
  });
</script>

<Modal onclose={close} width={560}>
  <div class="body">
    <h2 class="view-title">Import</h2>

    <section>
      <h3 class="label">Deck file</h3>
      <div class="box">
        <div>
          <p class="strong">.apkg file</p>
          <p class="muted small">A shared deck, or one exported from Anki. Cards you already have are kept.</p>
        </div>
        <button class="pill primary" disabled={!!busy} onclick={importFile}>Choose file</button>
      </div>
      <label class="check">
        <input type="checkbox" bind:checked={keepProgress} />
        <span>Take over the study progress from the file</span>
      </label>
    </section>

    {#if profiles.length > 0}
      <section>
        <h3 class="label">From Anki on this computer</h3>
        <div class="rows">
          {#each profiles as p (p.path)}
            <div class="box">
              <div>
                <p class="strong">{p.name}</p>
                <p class="muted small">
                  {fmtBytes(p.collectionBytes)} · decks, history, settings and media
                  {#if p.inUse}· Anki is open right now{/if}
                </p>
              </div>
              <button class="pill ghost" disabled={!!busy || p.inUse} onclick={() => adopt(p)}>Take over</button>
            </div>
          {/each}
        </div>
        <p class="faint small">The Anki profile is copied, not changed.</p>
      </section>
    {/if}

    {#if busy}<p class="status"><i class="spin"></i>{busy}</p>{/if}
    {#if result && !busy}<p class="status">{result}</p>{/if}
  </div>
</Modal>

<style>
  .body {
    padding: 30px 32px 28px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  .view-title {
    font-size: 34px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 18px;
    padding: 14px 0;
  }
  section > .box {
    padding: 16px 18px;
    border-radius: var(--r-inner);
    background: var(--surface-2);
  }
  .strong {
    font-weight: 550;
  }
  .small {
    font-size: 12.5px;
    margin-top: 2px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--muted);
    font-size: 13px;
    cursor: pointer;
  }
  .check input {
    accent-color: var(--accent);
    width: 15px;
    height: 15px;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    border-radius: var(--r-inner);
    background: var(--surface-2);
    font-size: 13px;
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 1.5px solid var(--line-strong);
    border-top-color: var(--fg);
    animation: spin 0.8s linear infinite;
    flex: none;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
