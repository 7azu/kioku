// Turns a pywal palette, or one of the built-in schemes, into the handful of
// colours the interface is built from. Everything else is mixed from these
// in CSS.

import type { WalTheme } from "./api";

export type Oklch = { l: number; c: number; h: number };

export type Palette = {
  dark: boolean;
  bg: string;
  fg: string;
  accent: string;
  onAccent: string;
};

/** The built-in schemes; the backgrounds are also in `src-tauri/src/main.rs`. */
const BUILTIN = {
  dark: { bg: "#0d0d0d", fg: "#f4f4f4" },
  light: { bg: "#f5f4f0", fg: "#171717" },
};

/** Accents to pick for a built-in scheme, as hues. */
export const ACCENTS = { rose: 15, amber: 70, green: 152, teal: 195, blue: 250, violet: 300 } as const;
export type Accent = keyof typeof ACCENTS;

/** Below this chroma a colour reads as grey. */
const GREY_CHROMA = 0.045;

export function hexToOklch(hex: string): Oklch {
  const n = parseInt(hex.slice(1), 16);
  const lin = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  const [r, g, b] = lin;
  const l_ = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m_ = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s_ = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l_ + 0.793617785 * m_ - 0.0040720468 * s_;
  const a = 1.9779984951 * l_ - 2.428592205 * m_ + 0.4505937099 * s_;
  const bb = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.808675766 * s_;
  const h = (Math.atan2(bb, a) * 180) / Math.PI;
  return { l: L, c: Math.hypot(a, bb), h: (h + 360) % 360 };
}

const css = ({ l, c, h }: Oklch) =>
  `oklch(${(l * 100).toFixed(1)}% ${c.toFixed(3)} ${h.toFixed(1)})`;

/**
 * `accent` is nudged in lightness until it stands out from the background.
 * Without one (a grey palette, or none picked) the text colour takes that
 * role.
 */
function finish(bgHex: string, fgHex: string, wanted: Oklch | null): Palette {
  const dark = hexToOklch(bgHex).l < 0.5;
  let accent: Oklch;
  if (!wanted) {
    accent = hexToOklch(fgHex);
  } else {
    accent = { ...wanted };
    // keep it readable as a fill next to the background
    accent.l = dark ? Math.max(accent.l, 0.72) : Math.min(accent.l, 0.6);
    accent.c = Math.min(accent.c, 0.17);
  }
  // text on the accent: whichever end of the scale is further away
  const onAccent = accent.l > 0.62 ? { l: 0.16, c: 0.01, h: accent.h } : { l: 0.98, c: 0.005, h: accent.h };
  return { dark, bg: bgHex, fg: fgHex, accent: css(accent), onAccent: css(onAccent) };
}

/** A pywal palette: its accent is the most colourful entry. */
export function derivePalette(theme: WalTheme): Palette {
  const candidates = theme.colors
    .slice(1, 7)
    .concat(theme.colors.slice(9, 15))
    .map(hexToOklch)
    .filter((c) => c.c >= GREY_CHROMA)
    .sort((a, b) => b.c - a.c);
  return finish(theme.background, theme.foreground, candidates[0] ?? null);
}

/** A built-in scheme, black on white or the other way round, with an accent if one is picked. */
export function builtinPalette(dark: boolean, accent: Accent | null = null): Palette {
  const base = dark ? BUILTIN.dark : BUILTIN.light;
  const hue = accent ? ACCENTS[accent] : undefined;
  return finish(base.bg, base.fg, hue === undefined ? null : { l: dark ? 0.8 : 0.55, c: 0.12, h: hue });
}

export function applyPalette(p: Palette, root: HTMLElement = document.documentElement) {
  root.style.setProperty("--bg", p.bg);
  root.style.setProperty("--fg", p.fg);
  root.style.setProperty("--accent", p.accent);
  root.style.setProperty("--on-accent", p.onAccent);
  root.dataset.scheme = p.dark ? "dark" : "light";
  root.style.colorScheme = p.dark ? "dark" : "light";
}
