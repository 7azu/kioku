<script lang="ts" generics="T extends string | number">
  let {
    options,
    value = $bindable(),
  }: { options: { value: T; label: string }[]; value: T } = $props();
</script>

<div class="seg" role="tablist">
  {#each options as o (o.value)}
    <button role="tab" aria-selected={o.value === value} class:on={o.value === value} onclick={() => (value = o.value)}>
      {o.label}
    </button>
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    padding: 3px;
    border-radius: var(--r-pill);
    background: var(--surface-2);
  }
  button {
    height: 24px;
    padding: 0 11px;
    border-radius: var(--r-pill);
    font-family: var(--font);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
    color: var(--muted);
    transition:
      background 0.15s var(--ease),
      color 0.15s var(--ease);
  }
  /* in a narrow box the entries move together */
  @container (max-width: 185px) {
    button {
      padding: 0 7px;
    }
  }
  button.on {
    background: var(--bg);
    color: var(--fg);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.18);
  }
</style>
