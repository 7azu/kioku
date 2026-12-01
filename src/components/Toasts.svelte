<script lang="ts">
  import { app } from "../lib/app.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast rise" class:error={t.kind === "error"}>{t.text}</div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    left: 50%;
    bottom: 26px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    z-index: 60;
    pointer-events: none;
  }
  .toast {
    max-width: min(560px, 80vw);
    padding: 10px 18px;
    border-radius: var(--r-pill);
    background: var(--fg);
    color: var(--bg);
    font-weight: 500;
    font-size: 13px;
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.25);
  }
  .toast.error {
    border-radius: 18px;
    background: var(--surface-3);
    color: var(--again);
    box-shadow:
      inset 0 0 0 1px color-mix(in oklab, var(--again) 40%, transparent),
      0 8px 30px rgb(0 0 0 / 0.25);
  }
</style>
