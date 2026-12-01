<script lang="ts">
  import type { Snippet } from "svelte";
  import { onMount } from "svelte";

  import { pushKeys } from "../lib/keys";

  let {
    onclose,
    width = 520,
    top = false,
    onkey,
    children,
  }: {
    onclose: () => void;
    width?: number;
    /** Sit near the top instead of the centre (command palette). */
    top?: boolean;
    onkey?: import("../lib/keys").KeyHandler;
    children: Snippet;
  } = $props();

  onMount(() =>
    pushKeys((k, e) => {
      if (k.key === "Escape") {
        onclose();
        return true;
      }
      return onkey ? onkey(k, e) : false;
    }, true),
  );
</script>

<div class="veil" class:top role="presentation" onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet rise" role="dialog" aria-modal="true" style:width="min({width}px, calc(100vw - 48px))">
    {@render children()}
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: grid;
    place-items: center;
    background: color-mix(in oklab, var(--bg) 62%, transparent);
    backdrop-filter: blur(10px);
  }
  .veil.top {
    align-items: start;
    padding-top: 14vh;
  }
  .sheet {
    max-height: calc(100vh - 80px);
    display: flex;
    flex-direction: column;
    border-radius: var(--r-card);
    background: var(--surface);
    box-shadow:
      inset 0 0 0 1px var(--line),
      0 30px 80px rgb(0 0 0 / 0.35);
    overflow: hidden;
  }
</style>
