<script lang="ts">
  // Thin vertical bars with a value read-out on hover.
  let {
    values,
    labels = [],
    tips = [],
    highlight = -1,
    height = 120,
    stacked,
  }: {
    values: number[];
    /** Axis text per bar; empty strings leave a gap. */
    labels?: string[];
    /** Hover text per bar. */
    tips?: string[];
    /** Index drawn in the accent colour. */
    highlight?: number;
    height?: number;
    /** Optional second series drawn below the baseline, like a mirror. */
    stacked?: number[];
  } = $props();

  let hovered = $state(-1);
  const max = $derived(Math.max(1, ...values, ...(stacked ?? [])));
  const active = $derived(hovered >= 0 ? hovered : highlight);
</script>

<div class="bars" style:height="{height}px" role="img" onmouseleave={() => (hovered = -1)}>
  {#each values as v, i (i)}
    <div class="slot" role="presentation" onmouseenter={() => (hovered = i)}>
      <div class="track">
        <div class="bar" class:on={i === active} class:zero={v === 0} style:height="{(v / max) * 100}%"></div>
      </div>
      {#if i === active && tips[i]}
        <div class="tip" style:bottom="calc({(v / max) * 100}% * {(height - 22) / height} + 28px)">{tips[i]}</div>
      {/if}
      <span class="lab" class:on={i === active}>{labels[i] ?? ""}</span>
    </div>
  {/each}
</div>

<style>
  .bars {
    display: flex;
    align-items: stretch;
    width: 100%;
    min-width: 0;
  }
  .slot {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .track {
    flex: 1;
    width: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    border-bottom: 1px solid var(--line);
  }
  .bar {
    width: 2px;
    min-height: 2px;
    border-radius: 2px 2px 0 0;
    background: var(--faint);
    transition:
      height 0.35s var(--ease),
      background 0.12s;
  }
  .bar.zero {
    background: var(--surface-3);
  }
  .bar.on {
    background: var(--accent);
    width: 3px;
  }
  .lab {
    height: 22px;
    padding-top: 7px;
    font-family: var(--font);
    font-weight: 600;
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--faint);
    white-space: nowrap;
  }
  .lab.on {
    color: var(--fg);
  }
  .tip {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    padding: 3px 9px;
    border-radius: var(--r-pill);
    background: var(--fg);
    color: var(--bg);
    font-family: var(--font);
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
    z-index: 2;
  }
</style>
