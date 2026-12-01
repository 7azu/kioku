// Keyboard handling. Views and overlays push a handler; the newest one gets
// each key first. A handler returns true when it used the key.

export type KeyInfo = {
  /** Normalised name: "a", "A", "1", "Enter", "Escape", "Space", "ArrowDown", "/", … */
  key: string;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  /** The key came from a text field (input, textarea, contenteditable). */
  typing: boolean;
};

export type KeyHandler = (k: KeyInfo, e: KeyboardEvent | null) => boolean;

type Layer = { handler: KeyHandler; modal: boolean };

const layers: Layer[] = [];

/**
 * Register a handler until the returned function is called. A modal layer
 * swallows everything below it.
 */
export function pushKeys(handler: KeyHandler, modal = false): () => void {
  const layer = { handler, modal };
  layers.push(layer);
  return () => {
    const i = layers.indexOf(layer);
    if (i >= 0) layers.splice(i, 1);
  };
}

export function normalise(key: string): string {
  if (key === " ") return "Space";
  if (key === "Esc") return "Escape";
  return key;
}

function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  if (target instanceof HTMLInputElement) {
    return !["checkbox", "radio", "button", "range"].includes(target.type);
  }
  return false;
}

/** Run a key through the layers. Returns true if one of them used it. */
export function dispatchKey(info: KeyInfo, e: KeyboardEvent | null = null): boolean {
  for (let i = layers.length - 1; i >= 0; i--) {
    if (layers[i].handler(info, e)) return true;
    if (layers[i].modal) return false;
  }
  return false;
}

export function onKeydown(e: KeyboardEvent) {
  if (e.isComposing || e.metaKey) return;
  if (["Shift", "Control", "Alt", "Meta", "AltGraph", "Dead"].includes(e.key)) return;
  const info: KeyInfo = {
    // Shift+Tab arrives under other names ("ISO_Left_Tab", "Backtab") on
    // some systems; the physical key is reliable.
    key: e.code === "Tab" ? "Tab" : normalise(e.key),
    ctrl: e.ctrlKey,
    alt: e.altKey,
    shift: e.shiftKey,
    typing: isTyping(e.target),
  };
  if (dispatchKey(info, e)) {
    e.preventDefault();
    e.stopPropagation();
  }
}

/** True for a plain key press that should act as a shortcut. */
export function plain(k: KeyInfo): boolean {
  return !k.typing && !k.ctrl && !k.alt;
}
