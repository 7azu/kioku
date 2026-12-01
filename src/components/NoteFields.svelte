<script lang="ts">
  // The fields and tags of one note. Fields hold HTML, so each one is an
  // editable region rather than a text box.
  import type { NoteView } from "../lib/api";
  import { fromDisplay, toDisplay } from "../lib/media";

  let {
    note,
    fields = $bindable(),
    tags = $bindable(),
  }: { note: NoteView; fields: string[]; tags: string } = $props();

  let editors: HTMLElement[] = $state([]);
  let loadedFor: NoteView | null = null;

  // Fill the editable regions when another note is loaded. Typing must not
  // rewrite them, or the caret would jump.
  $effect(() => {
    if (note === loadedFor || editors.length < note.fields.length) return;
    loadedFor = note;
    note.fields.forEach((html, i) => {
      if (editors[i]) editors[i].innerHTML = toDisplay(html);
    });
  });

  export function focusFirst() {
    editors[0]?.focus();
  }

  /** Reset the regions to the given contents (after adding a note). */
  export function setFields(values: string[]) {
    values.forEach((html, i) => {
      if (editors[i]) editors[i].innerHTML = toDisplay(html);
    });
    fields = [...values];
  }

  function read(i: number) {
    fields[i] = fromDisplay(editors[i].innerHTML);
  }

  function paste(e: ClipboardEvent) {
    const text = e.clipboardData?.getData("text/plain");
    if (text === undefined) return;
    e.preventDefault();
    document.execCommand("insertText", false, text);
  }

  function nextCloze(): number {
    let max = 0;
    for (const f of fields) for (const m of f.matchAll(/\{\{c(\d+)::/g)) max = Math.max(max, Number(m[1]));
    return max + 1;
  }

  function keydown(e: KeyboardEvent, i: number) {
    if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "c" && note.isCloze) {
      e.preventDefault();
      e.stopPropagation();
      const selected = window.getSelection()?.toString() ?? "";
      document.execCommand("insertText", false, `{{c${nextCloze()}::${selected}}}`);
      read(i);
    }
  }
</script>

<div class="fields">
  {#each note.fieldInfo as info, i (info.name)}
    <div class="fld">
      <span class="label">{info.name}</span>
      <div
        class="edit"
        bind:this={editors[i]}
        contenteditable="true"
        role="textbox"
        tabindex="0"
        aria-multiline="true"
        aria-label={info.name}
        dir={info.rtl ? "rtl" : "auto"}
        spellcheck="false"
        oninput={() => read(i)}
        onpaste={paste}
        onkeydown={(e) => keydown(e, i)}
      ></div>
    </div>
  {/each}
  <div class="fld">
    <span class="label">Tags</span>
    <input class="tags" bind:value={tags} placeholder="separated by spaces" spellcheck="false" />
  </div>
</div>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .fld {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 18px 16px;
    border-radius: var(--r-inner);
    background: var(--surface-2);
    transition: box-shadow 0.15s var(--ease);
  }
  .fld:focus-within {
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .edit {
    min-height: 26px;
    max-height: 34vh;
    overflow-y: auto;
    font-size: 16px;
    line-height: 1.5;
    user-select: text;
    cursor: text;
    overflow-wrap: anywhere;
  }
  .edit:focus,
  .tags:focus {
    outline: none;
  }
  .edit :global(img) {
    max-width: 100%;
    max-height: 180px;
    border-radius: 8px;
  }
  .tags {
    border: 0;
    padding: 0;
    background: transparent;
    font-size: 14px;
    user-select: text;
  }
  .tags::placeholder {
    color: var(--faint);
  }
</style>
