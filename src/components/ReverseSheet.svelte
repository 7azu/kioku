<script lang="ts">
  // Reverse cards for a deck: pick what the reverse card asks with.
  import Check from "@lucide/svelte/icons/check";
  import { onMount, untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";

  import { api, type ReverseType } from "../lib/api";
  import { app, attempt, findDeck, refresh, toast } from "../lib/app.svelte";
  import { fmtNum } from "../lib/format";
  import Modal from "./Modal.svelte";

  let props: { deckId: number } = $props();
  const deckId = untrack(() => props.deckId);
  const deck = findDeck(deckId);

  let types = $state<ReverseType[] | null>(null);
  /** Ticked fields, as "<note type id>:<field name>". */
  const picked = new SvelteSet<string>();
  let index = $state(0);
  let busy = $state(false);
  let list = $state<HTMLElement>();

  const key = (t: ReverseType, name: string) => `${t.notetypeId}:${name}`;
  const rows = $derived((types ?? []).flatMap((t) => t.fields.map((f) => ({ type: t, field: f }))));
  const close = () => (app.overlay = null);

  function toggle(i: number) {
    const row = rows[i];
    if (!row) return;
    const k = key(row.type, row.field.name);
    if (!picked.delete(k)) picked.add(k);
  }

  function move(step: number) {
    if (rows.length === 0) return;
    index = Math.max(0, Math.min(rows.length - 1, index + step));
    queueMicrotask(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }

  async function confirm() {
    if (busy || !types || picked.size === 0) return;
    busy = true;
    const choices = types.map((t) => ({
      notetypeId: t.notetypeId,
      fields: t.fields.filter((f) => picked.has(key(t, f.name))).map((f) => f.name),
    }));
    const made = await attempt(() => api.addReverse(deckId, choices));
    busy = false;
    if (!made) return;
    await attempt(refresh);
    const name = made.deck.split("::").at(-1);
    toast(
      made.cards > 0
        ? `${fmtNum(made.cards)} reverse ${made.cards === 1 ? "card" : "cards"} in “${name}”`
        : `Reverse cards of “${name}” updated`,
    );
    close();
  }

  onMount(async () => {
    const plan = await attempt(() => api.reversePlan(deckId));
    if (!plan) return close();
    for (const t of plan) for (const f of t.fields) if (f.suggested) picked.add(key(t, f.name));
    types = plan;
  });
</script>

<Modal
  onclose={close}
  width={620}
  onkey={(k) => {
    if (k.ctrl || k.alt) return false;
    switch (k.key) {
      case "j":
      case "ArrowDown":
        return (move(1), true);
      case "k":
      case "ArrowUp":
        return (move(-1), true);
      case "Space":
        return (toggle(index), true);
      case "Enter":
        return (void confirm(), true);
    }
    return false;
  }}
>
  <div class="head">
    <span class="label">{deck?.path.replaceAll("::", " › ") ?? ""}</span>
    <h2 class="title">Reverse cards</h2>
    <p class="muted small">
      A reverse card asks with the ticked fields and answers with the whole card. The cards get a deck of their own,
      “{deck?.name} (reverse)”, and are scheduled on their own.
    </p>
  </div>
  <div class="list scroll" bind:this={list}>
    {#if types && types.length === 0}
      <p class="muted none">This deck has no notes that can be reversed.</p>
    {/if}
    {#each types ?? [] as t (t.notetypeId)}
      <div class="type label">
        <span>{t.name}</span><i>·</i><span>{fmtNum(t.notes)} {t.notes === 1 ? "note" : "notes"}</span>
        {#if t.exists}<i>·</i><span>has reverse cards</span>{/if}
      </div>
      {#each t.fields as f (f.name)}
        {@const at = rows.findIndex((r) => r.type === t && r.field === f)}
        {@const on = picked.has(key(t, f.name))}
        <button class="item" class:on={at === index} onmousemove={() => (index = at)} onclick={() => toggle(at)}>
          <span class="box" class:checked={on}>{#if on}<Check size={13} strokeWidth={2.5} />{/if}</span>
          <span class="name">{f.name}</span>
          <span class="sample">{f.sample}</span>
        </button>
      {/each}
    {/each}
  </div>
  <div class="foot">
    <span class="keys faint"><kbd>␣</kbd> pick</span>
    <button class="pill ghost" onclick={close}>Cancel <kbd>Esc</kbd></button>
    <button class="pill primary" disabled={busy || picked.size === 0} onclick={confirm}>
      {types?.every((t) => t.exists) && (types?.length ?? 0) > 0 ? "Update" : "Create"} <kbd>↵</kbd>
    </button>
  </div>
  <p class="faint small sync">Changes the note type: the next sync has to send the whole collection.</p>
</Modal>

<style>
  .head {
    padding: 24px 26px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title {
    font-size: 18px;
  }
  .small {
    font-size: 12.5px;
    line-height: 1.45;
  }
  .head .small {
    margin-top: 6px;
  }
  .list {
    flex: 0 1 auto;
    min-height: 0;
    padding: 0 12px;
  }
  .none {
    padding: 18px 14px;
  }
  .type {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 14px 14px 6px;
  }
  .type span:first-child {
    color: var(--fg);
  }
  .type i {
    font-style: normal;
    color: var(--faint);
  }
  .item {
    display: grid;
    grid-template-columns: 18px minmax(0, 200px) minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 38px;
    padding: 0 14px;
    border-radius: 14px;
    text-align: left;
  }
  .item.on {
    background: var(--surface-2);
  }
  .box {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1.5px var(--faint);
    color: var(--on-accent);
  }
  .box.checked {
    background: var(--accent);
    box-shadow: none;
  }
  .name,
  .sample {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sample {
    font-size: 12.5px;
    color: var(--muted);
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px 26px 10px;
  }
  .keys {
    margin-right: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    white-space: nowrap;
  }
  .sync {
    padding: 0 26px 20px;
    text-align: right;
  }
</style>
