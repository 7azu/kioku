<script lang="ts">
  import { onMount, untrack } from "svelte";

  import { app, attempt } from "../lib/app.svelte";
  import Modal from "./Modal.svelte";

  let {
    title,
    label,
    value: initial,
    action,
    run,
  }: { title: string; label: string; value: string; action: string; run: (value: string) => void | Promise<void> } =
    $props();

  let value = $state(untrack(() => initial));
  let input: HTMLInputElement;
  let busy = $state(false);
  const close = () => (app.overlay = null);

  async function submit() {
    if (busy || !value.trim()) return;
    busy = true;
    const ok = await attempt(async () => {
      await run(value.trim());
      return true;
    });
    busy = false;
    if (ok) close();
  }

  onMount(() => {
    input.focus();
    input.select();
  });
</script>

<Modal onclose={close} width={440} onkey={(k) => (k.key === "Enter" ? (void submit(), true) : false)}>
  <div class="body">
    <h2 class="title">{title}</h2>
    <label>
      <span class="label">{label}</span>
      <input class="field" bind:this={input} bind:value spellcheck="false" />
    </label>
    <div class="actions">
      <button class="pill ghost" onclick={close}>Cancel <kbd>Esc</kbd></button>
      <button class="pill primary" disabled={busy || !value.trim()} onclick={submit}>{action} <kbd>↵</kbd></button>
    </div>
  </div>
</Modal>

<style>
  .body {
    padding: 26px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .title {
    font-size: 18px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
