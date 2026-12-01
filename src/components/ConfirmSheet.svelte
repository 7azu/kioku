<script lang="ts">
  import { app, attempt } from "../lib/app.svelte";
  import Modal from "./Modal.svelte";

  let {
    title,
    text,
    action,
    danger = false,
    run,
  }: { title: string; text: string; action: string; danger?: boolean; run: () => void | Promise<void> } = $props();

  let busy = $state(false);
  const close = () => (app.overlay = null);

  async function confirm() {
    if (busy) return;
    busy = true;
    await attempt(async () => run());
    close();
  }
</script>

<Modal onclose={close} width={440} onkey={(k) => (k.key === "Enter" ? (void confirm(), true) : false)}>
  <div class="body">
    <h2 class="title">{title}</h2>
    <p class="muted">{text}</p>
    <div class="actions">
      <button class="pill ghost" onclick={close}>Cancel <kbd>Esc</kbd></button>
      <button class="pill primary" class:danger disabled={busy} onclick={confirm}>{action} <kbd>↵</kbd></button>
    </div>
  </div>
</Modal>

<style>
  .body {
    padding: 26px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .title {
    font-size: 18px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  .danger {
    background: var(--again);
    color: var(--bg);
  }
  .danger:hover {
    background: color-mix(in oklab, var(--again) 88%, var(--bg));
  }
</style>
