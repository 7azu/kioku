// Field HTML refers to media by bare file name. To show it inside the app
// document those names are pointed at the media protocol, and turned back
// before saving.

import { convertFileSrc } from "@tauri-apps/api/core";

/**
 * Address of the media protocol: `kmedia://localhost/`, and on Windows
 * `http://kmedia.localhost/`, the only form its webview knows for a protocol
 * of the app.
 */
export const MEDIA_BASE: string = (() => {
  try {
    return convertFileSrc("", "kmedia");
  } catch {
    return "kmedia://localhost/";
  }
})();

/** The same as a source for a content security policy. */
export const MEDIA_SOURCE = MEDIA_BASE.startsWith("kmedia:") ? "kmedia:" : new URL(MEDIA_BASE).origin;

const ATTR = /(<(?:img|audio|video|source)\b[^>]*?\bsrc\s*=\s*)(["'])(.*?)\2/gi;

export function toDisplay(html: string): string {
  return html.replace(ATTR, (all, head: string, quote: string, src: string) => {
    if (/^(?:[a-z][a-z0-9+.-]*:|\/\/)/i.test(src)) return all;
    return `${head}${quote}${MEDIA_BASE}${encodeURIComponent(src)}${quote}`;
  });
}

export function fromDisplay(html: string): string {
  const cleaned = html.replace(ATTR, (all, head: string, quote: string, src: string) => {
    if (!src.startsWith(MEDIA_BASE)) return all;
    let name = src.slice(MEDIA_BASE.length);
    try {
      name = decodeURIComponent(name);
    } catch {
      // keep the raw name
    }
    return `${head}${quote}${name}${quote}`;
  });
  // An emptied editable element keeps a stray line break.
  return /^(?:<br\s*\/?>|\s|&nbsp;)*$/i.test(cleaned) ? "" : cleaned;
}
