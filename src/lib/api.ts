// Typed access to the Rust side. One function per command.

import { invoke } from "@tauri-apps/api/core";

import type { Accent } from "./theme";

export type DeckNode = {
  id: number;
  name: string;
  path: string;
  level: number;
  collapsed: boolean;
  filtered: boolean;
  newCount: number;
  learnCount: number;
  reviewCount: number;
  /** New cards waiting in the deck and its subdecks, whatever today's limit lets through. */
  newWaiting: number;
  total: number;
  children: DeckNode[];
};

export type DeckName = { id: number; name: string };

export type DeckOptions = {
  deckId: number;
  deckName: string;
  presetName: string;
  presetUseCount: number;
  newPerDay: number;
  reviewsPerDay: number;
  /** Limits of this deck alone; null = the preset decides. */
  deckNewLimit: number | null;
  deckReviewLimit: number | null;
  learnSteps: number[];
  relearnSteps: number[];
  fsrs: boolean;
  desiredRetention: number;
  maxIntervalDays: number;
  buryNew: boolean;
  buryReviews: boolean;
  autoplay: boolean;
  leechThreshold: number;
  /** New cards come in random order from each deck (a setting of the preset). */
  randomNew: boolean;
};

/** What a deck lets through of new cards per day. */
export type DeckLimit = { deckId: number; name: string; newPerDay: number };

export type ReverseField = { name: string; sample: string; suggested: boolean };
/** A note type of a deck and what its reverse card could ask with. */
export type ReverseType = { notetypeId: number; name: string; notes: number; exists: boolean; fields: ReverseField[] };
export type ReverseChoice = { notetypeId: number; fields: string[] };

export type QueueKind = "new" | "learning" | "review";
export type QueueCounts = { new: number; learning: number; review: number };

export type StudyCard = {
  cardId: number;
  noteId: number;
  deckName: string;
  templateIdx: number;
  question: string;
  answer: string;
  css: string;
  questionAudio: (string | null)[];
  answerAudio: (string | null)[];
  autoplay: boolean;
  typesAnswer: boolean;
  queue: QueueKind;
  counts: QueueCounts;
  intervals: [string, string, string, string];
  flag: number;
  maxAnswerSecs: number;
};

/** A card in free practice: shown like a study card, but never rated. */
export type PracticeCard = Omit<StudyCard, "queue" | "counts" | "intervals" | "maxAnswerSecs">;

export type Congrats = {
  learnRemaining: number;
  secsUntilNextLearn: number;
  reviewRemaining: boolean;
  newRemaining: boolean;
  haveBuried: boolean;
};

export type UndoState = { operation: string; undo: string; redo: string };
export type CardAction = "bury_card" | "bury_note" | "suspend_card" | "suspend_note";

export type NotetypeName = { id: number; name: string };
export type FieldInfo = { name: string; rtl: boolean; plainText: boolean; sticky: boolean };
export type NoteView = {
  id: number;
  notetypeId: number;
  notetypeName: string;
  isCloze: boolean;
  fieldInfo: FieldInfo[];
  fields: string[];
  tags: string[];
};
export type NoteInput = { id: number; notetypeId: number; fields: string[]; tags: string[] };
export type FieldsCheck =
  | "ok"
  | "empty"
  | "duplicate"
  | "missing_cloze"
  | "notetype_not_cloze"
  | "field_not_cloze";

export type BrowseRow = { cardId: number; cells: string[]; state: string };
export type CardPreview = {
  cardId: number;
  noteId: number;
  templateIdx: number;
  question: string;
  answer: string;
  css: string;
  questionAudio: (string | null)[];
  answerAudio: (string | null)[];
};
export type ReviewEntry = {
  time: number;
  kind: number;
  button: number;
  intervalSecs: number;
  takenSecs: number;
};
export type CardInfo = {
  cardId: number;
  noteId: number;
  deck: string;
  notetype: string;
  cardType: string;
  added: number;
  firstReview: number | null;
  latestReview: number | null;
  dueDate: number | null;
  duePosition: number | null;
  intervalDays: number;
  easePermille: number;
  reviews: number;
  lapses: number;
  averageSecs: number;
  totalSecs: number;
  stability: number | null;
  difficulty: number | null;
  retrievability: number | null;
  history: ReviewEntry[];
};

export type DayReviews = {
  day: number;
  learn: number;
  relearn: number;
  young: number;
  mature: number;
  filtered: number;
  total: number;
  millis: number;
};
export type DayCount = { day: number; count: number };
export type Retention = {
  youngPassed: number;
  youngFailed: number;
  maturePassed: number;
  matureFailed: number;
};
export type Stats = {
  nextDayAt: number;
  today: {
    answered: number;
    millis: number;
    correct: number;
    learn: number;
    review: number;
    relearn: number;
    matureCount: number;
    matureCorrect: number;
  };
  reviews: DayReviews[];
  futureDue: DayCount[];
  dailyLoad: number;
  added: DayCount[];
  cardCounts: {
    new: number;
    learn: number;
    relearn: number;
    young: number;
    mature: number;
    suspended: number;
    buried: number;
  };
  retention: {
    today: Retention;
    yesterday: Retention;
    week: Retention;
    month: Retention;
    year: Retention;
    allTime: Retention;
  };
  hours: { total: number; correct: number }[];
  buttons: { learning: number[]; young: number[]; mature: number[] };
  streak: {
    current: number;
    longest: number;
    daysStudied: number;
    totalReviews: number;
    studiedToday: boolean;
  };
  fsrs: boolean;
};

export type KanjiStat = {
  kanji: string;
  notes: number;
  cards: number;
  seenCards: number;
  /** Answers by button: Again, Hard, Good, Easy. */
  buttons: [number, number, number, number];
  avgIntervalDays: number;
  firstSeen: number | null;
  words: string[];
};

export type ImportSummary = {
  foundNotes: number;
  new: number;
  updated: number;
  duplicate: number;
  conflicting: number;
};
export type AnkiProfile = { name: string; path: string; collectionBytes: number; inUse: boolean };

export type WalTheme = {
  background: string;
  foreground: string;
  colors: string[];
  wallpaper: string | null;
};

export type Settings = {
  /** `theme`: cards take the app colours. `deck`: cards keep the deck's own colours. */
  cardColors?: "theme" | "deck";
  /** `auto` follows pywal where it is set up, else the system's light or dark mode. */
  colors?: "auto" | "dark" | "light";
  /** Accent of the built-in colours; none = the text colour. */
  accent?: Accent | null;
  /** Frame of the desktop around the window; `auto` leaves it out on tiling window managers. */
  frame?: "auto" | "on" | "off";
  /** Name for the greeting; empty = the login name. */
  userName?: string;
  /** Deck preselected on the home screen. */
  homeDeck?: number;
  /** Kanji grid: what the colour of a tile stands for. */
  kanjiColor?: "correct" | "strength";
  /** Kanji grid: search every field instead of only the word. */
  kanjiAllFields?: boolean;
  /** Kanji grid: count "Hard" as a wrong answer. */
  kanjiHardIsWrong?: boolean;
  /** Subdecks last chosen in a folder, by "practice:<deck id>" or "more:<deck id>". */
  picks?: Record<string, number[]>;
  /** Look for a new version on GitHub when kioku starts; on unless false. */
  updateCheck?: boolean;
};

/** A newer release on GitHub. */
export type UpdateInfo = {
  version: string;
  current: string;
  notes: string | null;
  /** Unix seconds of the release. */
  date: number | null;
  /** Why this copy cannot install it by itself; null when it can. */
  manual: string | null;
};

/** What the Rust side reports while installing an update. */
export type UpdateProgress = {
  stage: "download" | "sync" | "install" | "restart";
  downloaded: number;
  total: number | null;
};

/** Sync state as the Rust side keeps it; the server key never leaves it. */
export type SyncInfo = {
  endpoint: string | null;
  username: string | null;
  /** Unix seconds of the last successful sync. */
  lastSync: number | null;
  mediaRunning: boolean;
};

export type SyncOutcome = { kind: "synced" } | { kind: "fullSyncRequired"; uploadOk: boolean; downloadOk: boolean };

export const api = {
  deckTree: () => invoke<DeckNode[]>("deck_tree"),
  deckNames: () => invoke<DeckName[]>("deck_names"),
  createDeck: (name: string) => invoke<number>("create_deck", { name }),
  renameDeck: (deckId: number, name: string) => invoke<void>("rename_deck", { deckId, name }),
  removeDeck: (deckId: number) => invoke<number>("remove_deck", { deckId }),
  setDeckCollapsed: (deckId: number, collapsed: boolean) =>
    invoke<void>("set_deck_collapsed", { deckId, collapsed }),
  deckOptions: (deckId: number) => invoke<DeckOptions>("deck_options", { deckId }),
  setDeckOptions: (options: DeckOptions) => invoke<void>("set_deck_options", { options }),
  /** Daily numbers of new cards of a deck's direct subdecks. */
  subdeckLimits: (deckId: number) => invoke<DeckLimit[]>("subdeck_limits", { deckId }),
  setNewLimit: (deckId: number, limit: number | null) => invoke<void>("set_new_limit", { deckId, limit }),
  reversePlan: (deckId: number) => invoke<ReverseType[]>("reverse_plan", { deckId }),
  addReverse: (deckId: number, choices: ReverseChoice[]) =>
    invoke<{ cards: number; deck: string }>("add_reverse", { deckId, choices }),

  startStudy: (deckId: number) => invoke<void>("start_study", { deckId }),
  nextCard: () => invoke<StudyCard | null>("next_card"),
  /** Lets decks (each with its subdecks) hand out its daily new cards once more today; returns how many are due now. */
  moreNew: (decks: number[]) => invoke<number>("more_new", { decks }),
  /** Cards studied before that lie directly in these decks; null = in any deck. */
  practiceCards: (decks: number[] | null) => invoke<number[]>("practice_cards", { decks }),
  practiceCard: (cardId: number) => invoke<PracticeCard>("practice_card", { cardId }),
  answerCard: (cardId: number, rating: number, millisTaken: number) =>
    invoke<void>("answer_card", { cardId, rating, millisTaken }),
  compareTyped: (provided: string) => invoke<string>("compare_typed", { provided }),
  actOnCurrent: (action: CardAction) => invoke<void>("act_on_current", { action }),
  setFlag: (cardIds: number[], flag: number) => invoke<void>("set_flag", { cardIds, flag }),
  congrats: () => invoke<Congrats>("congrats"),
  unburyDeck: (deckId: number) => invoke<void>("unbury_deck", { deckId }),
  undo: () => invoke<UndoState>("undo"),
  redo: () => invoke<UndoState>("redo"),
  undoState: () => invoke<UndoState>("undo_state"),

  notetypeNames: () => invoke<NotetypeName[]>("notetype_names"),
  addingDefaults: () => invoke<{ deckId: number; notetypeId: number }>("adding_defaults"),
  newNote: (notetypeId: number) => invoke<NoteView>("new_note", { notetypeId }),
  getNote: (noteId: number) => invoke<NoteView>("get_note", { noteId }),
  checkNote: (note: NoteInput) => invoke<FieldsCheck>("check_note", { note }),
  addNote: (note: NoteInput, deckId: number) => invoke<number>("add_note", { note, deckId }),
  updateNote: (note: NoteInput) => invoke<void>("update_note", { note }),
  removeNotesOfCards: (cardIds: number[]) => invoke<number>("remove_notes_of_cards", { cardIds }),

  searchCards: (query: string, sortColumn: string | null = null, reverse = false) =>
    invoke<number[]>("search_cards", { query, sortColumn, reverse }),
  browserRows: (cardIds: number[]) => invoke<BrowseRow[]>("browser_rows", { cardIds }),
  previewCard: (cardId: number) => invoke<CardPreview>("preview_card", { cardId }),
  cardInfo: (cardId: number) => invoke<CardInfo>("card_info", { cardId }),
  suspendCards: (cardIds: number[]) => invoke<void>("suspend_cards", { cardIds }),
  restoreCards: (cardIds: number[]) => invoke<void>("restore_cards", { cardIds }),

  stats: (search = "") => invoke<Stats>("stats", { search }),
  kanjiGrid: (allFields: boolean) => invoke<KanjiStat[]>("kanji_grid", { allFields }),
  cardCount: () => invoke<number>("card_count"),
  ankiProfiles: () => invoke<AnkiProfile[]>("anki_profiles"),
  adoptAnkiProfile: (path: string) => invoke<number>("adopt_anki_profile", { path }),
  importPackage: (path: string, withScheduling: boolean) =>
    invoke<ImportSummary>("import_package", { path, withScheduling }),
  exportDeck: (deckId: number, path: string, withScheduling: boolean) =>
    invoke<number>("export_deck", { deckId, path, withScheduling }),

  getTheme: () => invoke<WalTheme | null>("get_theme"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  playAudio: (files: string[]) => invoke<void>("play_audio", { files }),
  stopAudio: () => invoke<void>("stop_audio"),

  syncInfo: () => invoke<SyncInfo>("sync_info"),
  syncLogin: (endpoint: string, username: string, password: string) =>
    invoke<SyncInfo>("sync_login", { endpoint, username, password }),
  syncLogout: () => invoke<void>("sync_logout"),
  syncNow: () => invoke<SyncOutcome>("sync_now"),
  syncFull: (upload: boolean) => invoke<void>("sync_full", { upload }),

  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  updateInstall: () => invoke<void>("update_install"),
};
