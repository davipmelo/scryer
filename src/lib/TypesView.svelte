<script lang="ts">
  import { api, type TypeRow } from "./api";
  import { bytes, count, isMac, pct } from "./format";

  let {
    onOpen,
    onSelection,
  }: {
    /** clique duplo: ver os maiores arquivos do tipo */
    onOpen: (ext: string) => void;
    onSelection: (types: TypeRow[], totalAlloc: number) => void;
  } = $props();

  let types = $state<TypeRow[]>([]);
  let loaded = $state(false);
  let selected = $state<Set<number>>(new Set());
  let cursor = $state(-1);
  let anchor = -1;
  const total = $derived(types.reduce((a, t) => a + t.alloc, 0));

  $effect(() => {
    api.fileTypes().then((r) => {
      types = r;
      loaded = true;
      selected = new Set();
      emit();
    });
  });

  function emit() {
    onSelection(
      [...selected].sort((a, b) => a - b).map((i) => types[i]),
      types.reduce((a, t) => a + t.alloc, 0),
    );
  }

  function range(a: number, b: number) {
    const out: number[] = [];
    for (let k = Math.min(a, b); k <= Math.max(a, b); k++) out.push(k);
    return out;
  }

  function click(e: MouseEvent, i: number) {
    const mod = isMac ? e.metaKey : e.ctrlKey;
    if (e.shiftKey) {
      const r = range(anchor < 0 ? i : anchor, i);
      selected = mod ? new Set([...selected, ...r]) : new Set(r);
    } else if (mod) {
      const s = new Set(selected);
      if (s.has(i)) s.delete(i);
      else s.add(i);
      selected = s;
      anchor = i;
    } else {
      selected = new Set([i]);
      anchor = i;
    }
    cursor = i;
    emit();
  }

  function onKey(e: KeyboardEvent) {
    const mod = isMac ? e.metaKey : e.ctrlKey;
    const go = (to: number) => {
      e.preventDefault();
      to = Math.max(0, Math.min(types.length - 1, to));
      if (e.shiftKey) selected = new Set(range(anchor < 0 ? to : anchor, to));
      else {
        selected = new Set([to]);
        anchor = to;
      }
      cursor = to;
      emit();
    };
    if (e.key === "ArrowDown") go(cursor + 1);
    else if (e.key === "ArrowUp") go(cursor - 1);
    else if (e.key === "Enter" && types[cursor]) onOpen(types[cursor].ext);
    else if (mod && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selected = new Set(types.map((_, k) => k));
      emit();
    }
  }
</script>

<div class="wrap">
  <div class="sub"><span class="hint">Clique duas vezes em um tipo para ver os maiores arquivos dele</span></div>
  <div class="table">
    <div class="thead cols">
      <div class="h">Tipo</div>
      <div class="h right">Arquivos</div>
      <div class="h right">Tamanho</div>
      <div class="h">% do total</div>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="tbody" tabindex="0" role="listbox" aria-multiselectable="true" onkeydown={onKey}>
      {#each types as t, i (t.ext)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="tr cols"
          class:sel={selected.has(i)}
          role="option"
          aria-selected={selected.has(i)}
          tabindex="-1"
          onclick={(e) => click(e, i)}
          ondblclick={() => onOpen(t.ext)}
        >
          <div class="ext">{#if t.ext}<span>.{t.ext}</span>{:else}<i>sem extensão</i>{/if}</div>
          <div class="right num muted">{count(t.count)}</div>
          <div class="right num size">{bytes(t.alloc)}</div>
          <div class="pctcell">
            <span class="bar"><i style:width="{total ? (t.alloc / total) * 100 : 0}%"></i></span>
            <span class="num muted">{pct(total ? t.alloc / total : 0)}</span>
          </div>
        </div>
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
    grid-template-columns: 1fr 48px;
    align-items: center;
    gap: 10px;
  }
  .pctcell .num {
    text-align: right;
    font-size: 12px;
  }
</style>
