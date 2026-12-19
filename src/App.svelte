<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick, untrack } from "svelte";

  import ConfirmSheet from "./components/ConfirmSheet.svelte";
  import DeckPickSheet from "./components/DeckPickSheet.svelte";
  import EditSheet from "./components/EditSheet.svelte";
  import FullSyncSheet from "./components/FullSyncSheet.svelte";
  import HelpSheet from "./components/HelpSheet.svelte";
  import ImportSheet from "./components/ImportSheet.svelte";
  import OptionsSheet from "./components/OptionsSheet.svelte";
  import Palette from "./components/Palette.svelte";
  import PromptSheet from "./components/PromptSheet.svelte";
  import ReverseSheet from "./components/ReverseSheet.svelte";
  import Rail from "./components/Rail.svelte";
  import Toasts from "./components/Toasts.svelte";
  import { api, type UpdateProgress, type WalTheme } from "./lib/api";
  import {
    app,
    applyColors,
    attempt,
    checkUpdate,
    dueOf,
    flatten,
    go,
    loadSyncInfo,
    refresh,
    setTheme,
    study,
    syncNow,
    toast,
    type View,
  } from "./lib/app.svelte";
  import { dispatchKey, onKeydown, pushKeys } from "./lib/keys";
  import Add from "./views/Add.svelte";
  import Browse from "./views/Browse.svelte";
  import Decks from "./views/Decks.svelte";
  import Home from "./views/Home.svelte";
  import Kanji from "./views/Kanji.svelte";
  import Settings from "./views/Settings.svelte";
  import Stats from "./views/Stats.svelte";
  import Study from "./views/Study.svelte";

  /**
   * The window stays hidden until the first view has its data; only then is
   * the interface built, so its intro plays while the window appears.
   */
  let booted = $state(false);
  async function reveal() {
    if (booted) return;
    booted = true;
    await tick();
    await invoke("show_window").catch(() => {});
  }

  /** View to return to when a study session ends. */
  let before: View = "home";
  let lastView: View = "home";
  $effect(() => {
    if (app.view === "study" && lastView !== "study") before = lastView;
    // A session is over, however it was left: the other devices get what was
    // learned. Untracked, so the sync's own state does not run this again.
    if (app.view !== "study" && lastView === "study") untrack(() => void syncNow(true, true));
    lastView = app.view;
  });

  /** The entries of the rail's pill, in its order: what Tab walks through. */
  const TABS: View[] = ["home", "decks", "browse", "add", "stats", "kanji"];
  const VIEWS: View[] = [...TABS, "settings"];

  /** `--view`, `--study` and, in debug builds, replayed keys. */
  type AppInfo = {
    version: string;
    userName: string;
    startView: string | null;
    startStudy: string | null;
    debugKeys: string[];
    justUpdated: boolean;
  };

  async function applyStartOptions(info: AppInfo | null) {
    if (!info) return;
    if (info.startStudy !== null) {
      const wanted = info.startStudy.toLowerCase();
      const all = flatten(app.decks, true);
      const deck =
        all.find((d) => d.path.toLowerCase() === wanted || d.name.toLowerCase() === wanted) ??
        all.find((d) => dueOf(d) > 0);
      if (deck) study({ id: deck.id, name: deck.path });
    } else if (info.startView && VIEWS.includes(info.startView as View)) {
      go(info.startView as View);
    }
    for (const key of info.debugKeys) {
      await new Promise((r) => setTimeout(r, 450));
      const ctrl = key.startsWith("C-");
      dispatchKey({ key: ctrl ? key.slice(2) : key, ctrl, alt: false, shift: false, typing: false });
    }
  }

  const GOTO: Record<string, View> = {
    h: "home",
    d: "decks",
    b: "browse",
    a: "add",
    s: "stats",
    k: "kanji",
    ",": "settings",
  };
  let gPending = false;
  let gTimer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => {
    window.addEventListener("keydown", onKeydown);
    const offKeys = pushKeys((k) => {
      if (k.ctrl && !k.alt && k.key.toLowerCase() === "k") {
        app.overlay = { kind: "palette" };
        return true;
      }
      if (k.ctrl && !k.alt && k.key.toLowerCase() === "s") {
        void syncNow();
        return true;
      }
      // Tab walks through the views, Shift+Tab backwards. Inside a text field
      // Tab keeps moving between fields; Ctrl+Tab switches from anywhere.
      if (k.key === "Tab" && !k.alt && (k.ctrl || !k.typing) && app.view !== "study") {
        // The settings are not part of the round; from there Tab enters it
        // at the first entry, Shift+Tab at the last.
        const at = TABS.indexOf(app.view);
        const next = at < 0 ? (k.shift ? TABS.length - 1 : 0) : (at + (k.shift ? -1 : 1) + TABS.length) % TABS.length;
        go(TABS[next], true);
        return true;
      }
      // Escape leaves a text field, so the single-key shortcuts work again.
      if (k.typing && k.key === "Escape" && document.activeElement instanceof HTMLElement) {
        document.activeElement.blur();
        return true;
      }
      if (k.typing || k.ctrl || k.alt) return false;
      if (k.key === "?") {
        app.overlay = { kind: "help" };
        return true;
      }
      // While studying, single letters belong to the card.
      if (app.view === "study") return false;
      if (gPending) {
        gPending = false;
        clearTimeout(gTimer);
        const view = GOTO[k.key];
        if (view) go(view);
        return true;
      }
      switch (k.key) {
        case "g":
          gPending = true;
          gTimer = setTimeout(() => (gPending = false), 1200);
          return true;
        case "/":
          go("browse");
          return true;
        case "a":
          go("add");
          return true;
        case ":":
          app.overlay = { kind: "palette" };
          return true;
      }
      return false;
    });

    let offTheme = () => {};
    let offMedia = () => {};
    let offClosing = () => {};
    let offUpdate = () => {};
    void (async () => {
      setTheme((await attempt(() => api.getTheme())) ?? null);
      const info = await invoke<AppInfo>("app_info").catch(() => null);
      app.accountName = info?.userName ?? "";
      offTheme = await listen<WalTheme>("theme-changed", (e) => setTheme(e.payload));
      offMedia = await listen<{ running: boolean; error: string | null }>("media-sync", (e) => {
        app.sync.media = e.payload.running;
        if (e.payload.error) toast(`Media: ${e.payload.error}`, "error");
      });
      offClosing = await listen("sync-closing", () => toast("Syncing before quitting …"));
      offUpdate = await listen<UpdateProgress>("update-progress", (e) => (app.update.progress = e.payload));
      app.settings = (await attempt(() => api.getSettings())) ?? {};
      applyColors();
      await attempt(refresh);
      await loadSyncInfo();
      // started straight into a view or a session: show that, not the home page
      const direct = info?.startStudy != null || info?.startView != null;
      if (!direct) await reveal();
      // pick up what was learned on the other device before studying here
      if (!info?.startStudy) await syncNow(true);
      const started = applyStartOptions(info);
      await reveal();
      if (info?.justUpdated) toast(`Updated to kioku ${info.version}`);
      else if (app.settings.updateCheck !== false) void checkUpdate(true);
      await started;
    })();

    return () => {
      window.removeEventListener("keydown", onKeydown);
      offKeys();
      offTheme();
      offMedia();
      offClosing();
      offUpdate();
    };
  });
</script>

{#if booted}
<div class="shell" class:focus={app.view === "study"}>
  {#if app.view !== "study"}<Rail />{/if}
  <main>
    {#key `${app.view} ${app.view === "study" ? app.session : 0}`}
      <div class="page" class:rise={app.view === "study"}>
        {#if app.view === "home"}<Home />
        {:else if app.view === "decks"}<Decks />
        {:else if app.view === "study"}<Study onleave={() => go(before)} />
        {:else if app.view === "browse"}<Browse />
        {:else if app.view === "add"}<Add />
        {:else if app.view === "stats"}<Stats />
        {:else if app.view === "kanji"}<Kanji />
        {:else}<Settings />{/if}
      </div>
    {/key}
  </main>
</div>
{/if}

{#if app.overlay}
  {@const o = app.overlay}
  {#if o.kind === "palette"}<Palette />
  {:else if o.kind === "help"}<HelpSheet />
  {:else if o.kind === "import"}<ImportSheet />
  {:else if o.kind === "options"}<OptionsSheet deckId={o.deckId} />
  {:else if o.kind === "pick"}<DeckPickSheet mode={o.mode} deckId={o.deckId} />
  {:else if o.kind === "reverse"}<ReverseSheet deckId={o.deckId} />
  {:else if o.kind === "edit"}<EditSheet noteId={o.noteId} onDone={o.onDone} />
  {:else if o.kind === "fullsync"}<FullSyncSheet uploadOk={o.uploadOk} downloadOk={o.downloadOk} />
  {:else if o.kind === "confirm"}<ConfirmSheet {...o} />
  {:else if o.kind === "prompt"}<PromptSheet {...o} />{/if}
{/if}

<Toasts />

<style>
  .shell {
    height: 100%;
    display: flex;
    min-width: 0;
  }
  main {
    flex: 1;
    min-width: 0;
    height: 100%;
  }
  .page {
    height: 100%;
  }
  .shell.focus main {
    max-width: 1180px;
    margin: 0 auto;
  }
</style>
