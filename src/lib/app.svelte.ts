// Shared interface state: current view, cached data, overlays, toasts.

import { invoke } from "@tauri-apps/api/core";

import {
  api,
  type DeckNode,
  type Settings,
  type Stats,
  type SyncInfo,
  type UpdateInfo,
  type UpdateProgress,
  type WalTheme,
} from "./api";
import { errorText, fmtNum } from "./format";
import { applyPalette, builtinPalette, derivePalette } from "./theme";

export type View = "home" | "decks" | "study" | "browse" | "add" | "stats" | "kanji" | "settings";

export type Overlay =
  | { kind: "palette" }
  | { kind: "help" }
  | { kind: "import" }
  | { kind: "options"; deckId: number }
  | { kind: "pick"; mode: "practice" | "more"; deckId: number }
  | { kind: "reverse"; deckId: number }
  | { kind: "edit"; noteId: number; onDone?: () => void }
  | { kind: "fullsync"; uploadOk: boolean; downloadOk: boolean }
  | {
      kind: "confirm";
      title: string;
      text: string;
      action: string;
      danger?: boolean;
      run: () => void | Promise<void>;
    }
  | {
      kind: "prompt";
      title: string;
      label: string;
      value: string;
      action: string;
      run: (value: string) => void | Promise<void>;
    };

export type Toast = { id: number; text: string; kind: "info" | "error" };

export const app = $state({
  view: "home" as View,
  loaded: false,
  decks: [] as DeckNode[],
  stats: null as Stats | null,
  cardCount: 0,
  settings: {} as Settings,
  /** Login name of the user; the greeting uses it unless the settings name one. */
  accountName: "",
  palette: builtinPalette(true),
  /** pywal has a colour scheme, so `auto` colours follow it. */
  wallpaperColors: false,
  studyDeck: null as { id: number; name: string } | null,
  /** Decks to study after the current one, in the same session. */
  studyQueue: [] as { id: number; name: string }[],
  /** The deck the session was started from, when it studies chosen subdecks of it. */
  studyFrom: null as { id: number; name: string } | null,
  /** Free practice: the cards of the round, in their order. Null while studying normally. */
  practice: null as number[] | null,
  /** Free practice: the decks the round draws from; null = all. */
  practiceScope: null as number[] | null,
  /** Counts the sessions started, so a new one replaces a running one. */
  session: 0,
  /** The current view was reached by walking through the views with Tab. */
  tabbing: false,
  /** Search the browse view should start with. */
  browseQuery: "",
  /** Where the browse view was left: the open deck (null = all decks), and whether a folder's cards were listed. */
  browse: { deck: null as number | null, listing: false },
  overlay: null as Overlay | null,
  /** Text of a running import; empty when none is running. */
  importing: "",
  toasts: [] as Toast[],
  sync: {
    info: null as SyncInfo | null,
    /** A collection sync is running. */
    busy: false,
    /** Media files are transferring in the background. */
    media: false,
    /** Why the last sync did not bring the two sides in step; null when it did. */
    error: null as string | null,
  },
  update: {
    /** The newer release the last check found; null when none was found. */
    found: null as UpdateInfo | null,
    checking: false,
    /** Unix milliseconds of the last check that went through. */
    checkedAt: null as number | null,
    /** What went wrong at the last check or install, in words for the user. */
    error: null as string | null,
    /** Set while installing. */
    progress: null as UpdateProgress | null,
  },
});

let toastId = 0;

export function toast(text: string, kind: Toast["kind"] = "info") {
  const id = ++toastId;
  app.toasts.push({ id, text, kind });
  setTimeout(
    () => {
      const i = app.toasts.findIndex((t) => t.id === id);
      if (i >= 0) app.toasts.splice(i, 1);
    },
    kind === "error" ? 6000 : 2600,
  );
}

export const fail = (err: unknown) => toast(errorText(err), "error");

/** Run an action and show its error, if any, instead of throwing. */
export async function attempt<T>(run: () => Promise<T>): Promise<T | undefined> {
  try {
    return await run();
  } catch (err) {
    fail(err);
    return undefined;
  }
}

/** What pywal has written, if it is set up. */
let wal: WalTheme | null = null;
const systemLight = window.matchMedia("(prefers-color-scheme: light)");
/** What the desktop was told about the window: dark, light, or null for "as the system", where it starts. */
let toldScheme: boolean | null = null;

/**
 * Work out the colours from the settings: `auto` follows pywal where it is
 * set up and the system's light or dark mode elsewhere; `dark` and `light`
 * are the built-in schemes with the picked accent.
 */
export function applyColors() {
  const mode = app.settings.colors ?? "auto";
  const followsSystem = mode === "auto" && !wal;
  app.palette =
    mode === "auto" && wal
      ? derivePalette(wal)
      : builtinPalette(mode === "auto" ? !systemLight.matches : mode === "dark", app.settings.accent ?? null);
  applyPalette(app.palette);
  // the title bar of the desktop goes along, where there is one
  const scheme = followsSystem ? null : app.palette.dark;
  if (scheme !== toldScheme) {
    toldScheme = scheme;
    void invoke("set_scheme", { dark: scheme }).catch(() => {});
  }
}

systemLight.addEventListener("change", applyColors);

export function setTheme(theme: WalTheme | null) {
  wal = theme;
  app.wallpaperColors = theme !== null;
  applyColors();
}

let audioErrorAt = 0;

/** Play media files of the collection. A failure is said once, not again for every card. */
export function playFiles(files: string[]) {
  api.playAudio(files).catch((err) => {
    if (Date.now() - audioErrorAt < 60_000) return;
    audioErrorAt = Date.now();
    fail(err);
  });
}

/** Reload decks and statistics after anything that changes them. */
export async function refresh() {
  const [decks, stats, cardCount] = await Promise.all([api.deckTree(), api.stats(), api.cardCount()]);
  app.decks = decks;
  app.stats = stats;
  app.cardCount = cardCount;
  app.loaded = true;
}

export function go(view: View, tabbing = false) {
  if (view === "study") return;
  app.overlay = null;
  app.tabbing = tabbing;
  app.view = view;
}

type DeckRef = { id: number; name: string };

/**
 * Study a deck; `then` are decks to go on with in the same session once it
 * has nothing left, `from` the folder they were chosen in.
 */
export function study(deck: DeckRef, then: DeckRef[] = [], from: DeckRef | null = null) {
  app.overlay = null;
  app.studyDeck = { id: deck.id, name: deck.name };
  app.studyQueue = then;
  app.studyFrom = from;
  app.practice = null;
  app.session += 1;
  app.view = "study";
}

/** Today's new cards of the deck are done, and more are waiting in it. */
export const canLearnMore = (d: DeckNode) => d.newCount === 0 && d.newWaiting > 0;

/** A deck of the loaded tree by its id. */
export const findDeck = (id: number) => flatten(app.decks, true).find((d) => d.id === id);

/** A deck's own id and those of all decks below it. */
export const subtreeIds = (deck: DeckNode): number[] => flatten([deck], true).map((d) => d.id);

/**
 * Another round of new cards today: each of the decks hands out its daily
 * number once more, and a session goes through them one after the other.
 * Tomorrow is not touched. `from` is the folder the decks were chosen in.
 */
export async function learnMore(decks: DeckRef[], from: DeckRef | null = null) {
  if (decks.length === 0) return;
  const count = await attempt(() => api.moreNew(decks.map((d) => d.id)));
  if (count === undefined) return;
  if (count === 0) {
    toast("No new cards are waiting there.");
    return;
  }
  toast(count === 1 ? "One more new card for today" : `${fmtNum(count)} more new cards for today`);
  study(decks[0], decks.slice(1), from);
}

/**
 * `learnMore` for a deck from the tree, or the reason it cannot. A folder
 * first asks which of its subdecks are meant.
 */
export function learnMoreOf(deck: DeckNode) {
  if (deck.newWaiting === 0) toast("No new cards are waiting in this deck.");
  else if (deck.children.length > 0) app.overlay = { kind: "pick", mode: "more", deckId: deck.id };
  else if (deck.newCount > 0) toast("Today's new cards are not all studied yet.");
  else void learnMore([{ id: deck.id, name: deck.path }]);
}

/** Free practice for a deck from the tree. A folder first asks which of its subdecks are meant. */
export function practiseOf(deck: DeckNode) {
  if (deck.children.length > 0) app.overlay = { kind: "pick", mode: "practice", deckId: deck.id };
  else void practise({ id: deck.id, name: deck.path }, [deck.id]);
}

/**
 * Free practice: go through the cards already studied in the given decks
 * (null = in every deck) in random order. Nothing is rated, so the scheduling
 * stays as it is. `deck` is what the round is named after.
 */
export async function practise(deck: DeckRef | null, decks: number[] | null) {
  const ids = await attempt(() => api.practiceCards(decks));
  if (!ids) return;
  if (ids.length === 0) {
    toast(decks ? "You have not studied any card there yet." : "You have not studied any card yet.");
    return;
  }
  for (let i = ids.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [ids[i], ids[j]] = [ids[j], ids[i]];
  }
  app.overlay = null;
  app.studyDeck = deck ? { id: deck.id, name: deck.name } : null;
  app.practice = ids;
  app.practiceScope = decks;
  app.session += 1;
  app.view = "study";
}

export function browse(query: string) {
  app.browseQuery = query;
  go("browse");
}

export async function saveSettings(patch: Partial<Settings>) {
  app.settings = { ...app.settings, ...patch };
  if ("colors" in patch || "accent" in patch) applyColors();
  await attempt(() => api.setSettings($state.snapshot(app.settings)));
}

export async function loadSyncInfo() {
  const info = await api.syncInfo().catch(() => null);
  if (info) {
    app.sync.info = info;
    app.sync.media = info.mediaRunning;
  }
}

/**
 * Sync with the server, if one is set up. `quiet` leaves out the success
 * message (start of the app); errors always show. `unasked` is the sync after
 * a study session, which nobody is waiting for: it says what went wrong once
 * and not again after every session, and it leaves a full sync to be asked
 * for, since that sheet's keys replace a collection.
 */
export async function syncNow(quiet = false, unasked = false) {
  if (!app.sync.info?.endpoint) {
    if (!quiet) toast("No sync server set up yet: Settings › Sync.");
    return;
  }
  if (app.sync.busy) return;
  // a running session would keep showing cards from before the sync
  if (app.view === "study") {
    if (!quiet) toast("Sync after studying.");
    return;
  }
  app.sync.busy = true;
  const standing = app.sync.error;
  const report = (error: string, text = error) => {
    app.sync.error = error;
    if (!unasked || error !== standing) toast(text, "error");
  };
  try {
    const out = await api.syncNow();
    if (out.kind === "fullSyncRequired") {
      const error = "One side has to replace the other.";
      if (unasked) {
        report(error, "Sync: one side has to replace the other. Ctrl S to choose.");
      } else {
        app.sync.error = error;
        app.overlay = { kind: "fullsync", uploadOk: out.uploadOk, downloadOk: out.downloadOk };
      }
    } else {
      app.sync.error = null;
      if (!quiet) toast("Synced");
    }
    await refresh();
  } catch (err) {
    report(errorText(err));
  } finally {
    // the new time first, so nothing shows the old one in between
    await loadSyncInfo();
    app.sync.busy = false;
  }
}

/**
 * Ask GitHub for a newer release. `quiet` (the check on start) shows no
 * error and only a toast when there is something new.
 */
export async function checkUpdate(quiet = false) {
  if (app.update.checking || app.update.progress) return;
  app.update.checking = true;
  if (!quiet) app.update.error = null;
  try {
    const found = await api.updateCheck();
    app.update.found = found;
    app.update.checkedAt = Date.now();
    app.update.error = null;
    if (found && quiet) toast(`kioku ${found.version} is available: Settings › Updates`);
  } catch (err) {
    if (!quiet) app.update.error = errorText(err);
  } finally {
    app.update.checking = false;
  }
}

/** Download and install the update found; kioku starts again when it is done. */
export async function installUpdate() {
  if (!app.update.found || app.update.progress) return;
  app.update.error = null;
  app.update.progress = { stage: "download", downloaded: 0, total: null };
  try {
    await api.updateInstall();
  } catch (err) {
    app.update.error = errorText(err);
    app.update.progress = null;
  }
}

export const dueOf = (d: DeckNode) => d.newCount + d.learnCount + d.reviewCount;

/** Depth-first list of decks; children of collapsed decks are left out. */
export function flatten(decks: DeckNode[], all = false): DeckNode[] {
  const out: DeckNode[] = [];
  const walk = (nodes: DeckNode[]) => {
    for (const n of nodes) {
      out.push(n);
      if (all || !n.collapsed) walk(n.children);
    }
  };
  walk(decks);
  return out;
}
