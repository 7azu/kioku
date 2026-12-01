<script lang="ts">
  // Shows card HTML from a deck. Deck templates carry their own CSS and
  // scripts, so they run in a sandboxed iframe without network access; the
  // frame talks to the app only through messages.
  import uiFont from "../assets/fonts/SpaceGrotesk.ttf?inline";
  import { onMount } from "svelte";

  import { app } from "../lib/app.svelte";
  import { dispatchKey, normalise } from "../lib/keys";
  import { MEDIA_BASE, MEDIA_SOURCE } from "../lib/media";

  let {
    html,
    css,
    templateIdx = 0,
    side = "question",
    onaudio,
    ontyped,
  }: {
    html: string;
    css: string;
    templateIdx?: number;
    side?: "question" | "answer";
    onaudio?: (side: "q" | "a", idx: number) => void;
    ontyped?: (value: string) => void;
  } = $props();

  let frame: HTMLIFrameElement;
  let ready = $state(false);

  const themed = $derived((app.settings.cardColors ?? "theme") === "theme");

  const BASE_CSS = `
@font-face { font-family: "Kioku Sans"; src: url("${uiFont}") format("truetype"); font-weight: 300 700; }
html { height: 100%; scrollbar-width: none; }
::-webkit-scrollbar { display: none; }
body {
  margin: 0; padding: 34px 40px; min-height: 100%; box-sizing: border-box;
  font-family: "Kioku Sans", "Noto Sans CJK JP", "Noto Sans", sans-serif;
  font-size: 20px; line-height: 1.5; text-align: center; overflow-wrap: break-word;
  color: var(--fg); background: transparent;
}
img { max-width: 100%; max-height: 80vh; height: auto; }
hr { border: 0; height: 1px; background: color-mix(in oklab, currentColor 14%, transparent); margin: 24px auto; }
a { color: inherit; }
::selection { background: color-mix(in oklab, currentColor 22%, transparent); }
.kioku-audio {
  display: inline-grid; place-items: center; width: 38px; height: 38px; margin: 2px; padding: 0 0 0 2px;
  border: 0; border-radius: 50%; vertical-align: middle; cursor: pointer; transition: background .15s;
  /* neutral, so it shows on any page colour a deck may choose */
  color: #9a9a9a; background: rgb(128 128 128 / .2);
}
.kioku-audio:hover { background: rgb(128 128 128 / .34); }
input#typeans {
  font: inherit; font-size: 18px; text-align: center; color: inherit; outline: none;
  display: block; box-sizing: border-box; width: min(100%, 440px); margin: 16px auto 0;
  padding: 10px 18px; border-radius: 999px;
  border: 1px solid color-mix(in oklab, currentColor 18%, transparent);
  background: color-mix(in oklab, currentColor 5%, transparent);
}
input#typeans:focus { border-color: color-mix(in oklab, currentColor 40%, transparent); }
#kioku-typeans { margin: 12px 0; }
code#typeans { font-family: "JetBrainsMono Nerd Font", "JetBrains Mono", monospace; font-size: 18px; line-height: 1.9; }
.typeGood, .typeBad, .typeMissed { padding: 2px 3px; border-radius: 5px; }
.typeGood { background: color-mix(in oklab, oklch(72% .15 152) 32%, transparent); }
.typeBad { background: color-mix(in oklab, oklch(66% .18 25) 36%, transparent); }
.typeMissed { background: color-mix(in oklab, currentColor 14%, transparent); }
`;

  // Runs inside the frame.
  const BOOT = `(() => {
  const qa = document.getElementById("qa");
  const post = (m) => parent.postMessage(Object.assign({ kioku: true }, m), "*");
  const rerun = (root) => root.querySelectorAll("script").forEach((old) => {
    const s = document.createElement("script");
    for (const a of old.attributes) s.setAttribute(a.name, a.value);
    s.textContent = old.textContent;
    old.replaceWith(s);
  });
  addEventListener("message", (e) => {
    const m = e.data;
    if (!m || !m.kioku || m.type !== "show") return;
    const root = document.documentElement;
    for (const k in m.vars) root.style.setProperty(k, m.vars[k]);
    root.className = m.dark ? "night-mode" : "";
    document.body.className = m.bodyClass;
    const over = document.getElementById("over");
    over.textContent = "";
    document.getElementById("deck").textContent = m.css;
    // A deck drawn for a dark page uses light text colours of its own. On a
    // light app theme those would vanish, so such a card keeps its page.
    let css = m.over;
    if (css && !m.dark) {
      const p = (getComputedStyle(document.body).backgroundColor.match(/[0-9.]+/g) || []).map(Number);
      const opaque = p.length >= 3 && (p.length < 4 || p[3] > 0.5);
      if (opaque && (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]) / 255 < 0.4) css = "";
    }
    over.textContent = css;
    qa.innerHTML = m.html;
    rerun(qa);
    const input = document.querySelector("input#typeans");
    if (input) input.focus();
    const answer = document.getElementById("answer");
    if (m.side === "answer" && answer) answer.scrollIntoView({ block: "start" });
    else scrollTo(0, 0);
  });
  const isField = (t) => t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable);
  addEventListener("keydown", (e) => {
    if (e.isComposing) return;
    const typing = isField(e.target);
    post({ type: "key", key: e.key, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, typing });
    if (!typing && (e.key === " " || e.key === "Enter")) e.preventDefault();
  }, true);
  addEventListener("input", (e) => {
    if (e.target && e.target.id === "typeans") post({ type: "typed", value: e.target.value });
  }, true);
  addEventListener("click", (e) => {
    const el = e.target instanceof Element ? e.target : null;
    const audio = el && el.closest(".kioku-audio");
    if (audio) { post({ type: "audio", side: audio.dataset.side, idx: Number(audio.dataset.idx) }); return; }
    const link = el && el.closest("a[href]");
    if (link && !link.getAttribute("href").startsWith("#")) e.preventDefault();
  }, true);
  post({ type: "ready" });
})();`;

  const CSP = [
    "default-src 'none'",
    `img-src ${MEDIA_SOURCE} data: blob:`,
    `media-src ${MEDIA_SOURCE} data: blob:`,
    `font-src ${MEDIA_SOURCE} data:`,
    `style-src 'unsafe-inline' ${MEDIA_SOURCE}`,
    `script-src 'unsafe-inline' 'unsafe-eval' ${MEDIA_SOURCE}`,
  ].join("; ");

  const srcdoc = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${CSP}">
<base href="${MEDIA_BASE}">
<style>${BASE_CSS}</style><style id="deck"></style><style id="over"></style>
</head><body class="card"><div id="qa"></div><script>${BOOT}<\/script></body></html>`;

  // With themed cards the deck keeps its layout but not its page colours.
  const THEME_OVERRIDE = `html, html body.card { background: transparent; color: var(--fg); }
.kioku-audio { color: var(--fg); background: color-mix(in oklab, var(--fg) 9%, transparent); }
.kioku-audio:hover { background: color-mix(in oklab, var(--fg) 17%, transparent); }`;

  function show() {
    if (!ready || !frame?.contentWindow) return;
    const dark = app.palette.dark;
    frame.contentWindow.postMessage(
      {
        kioku: true,
        type: "show",
        html,
        css,
        side,
        dark,
        over: themed ? THEME_OVERRIDE : "",
        bodyClass: `card card${templateIdx + 1}${dark ? " nightMode night_mode" : ""}`,
        vars: { "--fg": app.palette.fg, "--bg": app.palette.bg, "--accent": app.palette.accent },
      },
      "*",
    );
  }

  $effect(show);

  onMount(() => {
    const onMessage = (e: MessageEvent) => {
      if (e.source !== frame?.contentWindow) return;
      const m = e.data;
      if (!m || m.kioku !== true) return;
      if (m.type === "ready") ready = true;
      else if (m.type === "audio" && (m.side === "q" || m.side === "a")) onaudio?.(m.side, Number(m.idx));
      else if (m.type === "typed") ontyped?.(String(m.value ?? ""));
      else if (m.type === "key" && typeof m.key === "string") {
        dispatchKey({
          key: normalise(m.key),
          ctrl: !!m.ctrl,
          alt: !!m.alt,
          shift: !!m.shift,
          typing: !!m.typing,
        });
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  });
</script>

<iframe bind:this={frame} title="Card" sandbox="allow-scripts" {srcdoc} class:paper={!themed}></iframe>

<style>
  iframe {
    display: block;
    width: 100%;
    height: 100%;
    border: 0;
    background: transparent;
    color-scheme: normal;
  }
  iframe.paper {
    border-radius: var(--r-inner);
  }
</style>
