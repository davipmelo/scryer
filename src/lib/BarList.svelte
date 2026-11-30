<script lang="ts" module>
  // Lista de barras horizontais: rótulo | barra | valor (+ detalhe). Uma série só, na cor do app
  // (ou a cor de cada item, quando a cor é a própria identidade, como nas tags).
  export interface BarItem {
    key: string;
    label: string;
    value: number;
    valueText: string;
    detail?: string;
    color?: string;
    swatch?: string; // bolinha antes do rótulo
    muted?: boolean;
    tip?: string[];
  }

</script>

<script lang="ts">
  let {
    items,
    onPick,
    onTip,
  }: {
    items: BarItem[];
    onPick?: (key: string) => void;
    onTip: (e: MouseEvent | null, lines?: string[]) => void;
  } = $props();

  const max = $derived(Math.max(1, ...items.map((i) => i.value)));
</script>

<div class="bars">
  {#each items as it (it.key)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="row"
      class:click={!!onPick && !it.muted}
      class:muted={it.muted}
      onclick={() => onPick && !it.muted && onPick(it.key)}
      onmousemove={(e) => onTip(e, it.tip ?? [it.label, it.valueText])}
      onmouseleave={() => onTip(null)}
    >
      <div class="label">
        {#if it.swatch}<i class="sw" style:background={it.swatch}></i>{/if}
        <span>{it.label}</span>
      </div>
      <div class="track">
        <i style:width="{Math.max(it.value > 0 ? 0.6 : 0, (it.value / max) * 100)}%" style:background={it.color ?? "var(--accent)"}></i>
      </div>
      <div class="val num">{it.valueText}</div>
      <div class="det num">{it.detail ?? ""}</div>
    </div>
  {/each}
</div>

<style>
  .bars {
    display: flex;
    flex-direction: column;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(90px, 0.9fr) 1.6fr 74px 96px;
    align-items: center;
    gap: 12px;
    height: 28px;
    padding: 0 8px;
    margin: 0 -8px;
    border-radius: 6px;
  }
  .row:hover {
    background: var(--hover);
  }
  .row.click {
    cursor: pointer;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .label span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sw {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    flex: none;
  }
  .track {
    position: relative;
    height: 10px;
  }
  .track i {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    border-radius: 0 4px 4px 0;
  }
  .val {
    text-align: right;
    font-weight: 600;
  }
  .det {
    text-align: right;
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
  }
  .row.muted .label,
  .row.muted .val {
    color: var(--muted);
  }
  .row.muted .track i {
    background: var(--faint) !important;
  }
</style>
