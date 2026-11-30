<script lang="ts">
  import { api, type TypeRow } from "./api";
  import { bytes, count, pct } from "./format";

  let { rev, onPick }: { rev: number; onPick: (ext: string) => void } = $props();

  let types = $state<TypeRow[]>([]);
  let loaded = $state(false);
  const total = $derived(types.reduce((a, t) => a + t.alloc, 0));

  $effect(() => {
    rev;
    api.fileTypes().then((r) => {
      types = r;
      loaded = true;
    });
  });
</script>

<div class="wrap">
  <div class="sub"><span class="hint">Clique em um tipo para ver os maiores arquivos dele</span></div>
  <div class="table">
    <div class="thead cols">
      <div class="h">Tipo</div>
      <div class="h right">Arquivos</div>
      <div class="h right">Tamanho</div>
      <div class="h">% do total</div>
    </div>
    <div class="tbody">
      {#each types as t (t.ext)}
        <button class="tr cols" onclick={() => onPick(t.ext)}>
          <div class="ext">{#if t.ext}<span>.{t.ext}</span>{:else}<i>sem extensão</i>{/if}</div>
          <div class="right num muted">{count(t.count)}</div>
          <div class="right num size">{bytes(t.alloc)}</div>
          <div class="pctcell">
            <span class="bar"><i style:width="{total ? (t.alloc / total) * 100 : 0}%"></i></span>
            <span class="num muted">{pct(total ? t.alloc / total : 0)}</span>
          </div>
        </button>
      {:else}
        {#if loaded}<div class="empty">Nenhum arquivo.</div>{/if}
      {/each}
    </div>
  </div>
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
    flex: 1;
    min-height: 0;
  }
  .sub {
    display: flex;
    align-items: center;
    min-height: 28px;
  }
  .hint {
    color: var(--muted);
  }
  .cols {
    grid-template-columns: minmax(140px, 1fr) 100px 100px minmax(160px, 1.2fr);
  }
  .h {
    padding: 0 6px;
  }
  .h.right {
    text-align: right;
  }
  button.tr {
    width: 100%;
    border: 0;
    background: transparent;
    text-align: left;
  }
  button.tr:hover {
    background: var(--hover);
  }
  .ext span {
    display: inline-block;
    padding: 1px 7px;
    border-radius: 5px;
    background: var(--bar-track);
    font-family: ui-monospace, "SF Mono", "Cascadia Mono", Consolas, monospace;
    font-size: 12px;
  }
  .ext i {
    color: var(--muted);
  }
  .size {
    font-weight: 550;
  }
  .pctcell {
    display: grid;
    grid-template-columns: 1fr 46px;
    align-items: center;
    gap: 8px;
  }
  .pctcell .num {
    text-align: right;
    font-size: 12px;
  }
</style>
