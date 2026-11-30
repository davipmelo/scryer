<script lang="ts">
  import { api, type FileRow } from "./api";
  import { bytes, date, dateLong, isMac } from "./format";
  import Icon from "./Icon.svelte";
  import TagDots from "./TagDots.svelte";

  let {
    ext,
    tagFilter,
    onClearExt,
    onMenu,
    onReveal,
    onSelection,
  }: {
    ext: string | null;
    tagFilter: number;
    onClearExt: () => void;
    onMenu: (e: MouseEvent, f: FileRow, ids: number[]) => void;
    onReveal: (id: number) => void;
    onSelection: (ids: number[], cursor: number | null) => void;
  } = $props();

  const LIMIT = 1000;
  let files = $state<FileRow[]>([]);
  let loaded = $state(false);
  let selected = $state<Set<number>>(new Set()); // posições na lista
  let cursor = $state(-1);
  let anchor = -1;
  let body = $state<HTMLDivElement>();

  $effect(() => {
    const e = ext;
    const tf = tagFilter;
    api.largestFiles(LIMIT, e, tf).then((r) => {
      files = r;
      loaded = true;
      selected = r.length ? new Set([0]) : new Set();
      cursor = anchor = r.length ? 0 : -1;
      emit();
    });
  });

  function emit() {
    onSelection(
      [...selected].map((i) => files[i]?.id).filter((x): x is number => x != null),
      files[cursor]?.id ?? null,
    );
  }

  function show(i: number) {
    const el = body?.querySelectorAll(".tr")[i] as HTMLElement | undefined;
    el?.scrollIntoView({ block: "nearest" });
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
      to = Math.max(0, Math.min(files.length - 1, to));
      if (e.shiftKey) selected = new Set(range(anchor < 0 ? to : anchor, to));
      else {
        selected = new Set([to]);
        anchor = to;
      }
      cursor = to;
      show(to);
      emit();
    };
    if (e.key === "ArrowDown") go(cursor + 1);
    else if (e.key === "ArrowUp") go(cursor - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(files.length - 1);
    else if (e.key === "Enter" && files[cursor]) onReveal(files[cursor].id);
    else if (mod && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selected = new Set(files.map((_, k) => k));
      emit();
    }
  }

  function menu(e: MouseEvent, i: number) {
    e.preventDefault();
    if (!selected.has(i)) {
      selected = new Set([i]);
      anchor = i;
    }
    cursor = i;
    emit();
    onMenu(e, files[i], [...selected].map((k) => files[k].id));
  }
</script>

<div class="wrap">
  <div class="sub">
    {#if ext !== null}
      <span class="chip">
        Só arquivos <b>{ext ? `.${ext}` : "sem extensão"}</b>
        <button onclick={onClearExt} title="Mostrar todos"><Icon name="close" size={12} /></button>
      </span>
    {:else}
      <span class="hint">Os {LIMIT.toLocaleString("pt-BR")} maiores arquivos de toda a pasta varrida{tagFilter ? ", só com as tags do filtro" : ""}</span>
    {/if}
  </div>

  <div class="table">
    <div class="thead cols">
      <div class="h">Nome</div>
      <div class="h center">Tags</div>
      <div class="h">Pasta</div>
      <div class="h right">Tamanho</div>
      <div class="h right">Modificado</div>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="tbody" bind:this={body} tabindex="0" role="listbox" aria-multiselectable="true" onkeydown={onKey}>
      {#each files as f, i (f.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="tr cols"
          class:sel={selected.has(i)}
          role="option"
          aria-selected={selected.has(i)}
          tabindex="-1"
          title={`${f.folder}\nOcupa no disco: ${bytes(f.alloc)}\nModificado: ${dateLong(f.mtime)}`}
          onclick={(e) => click(e, i)}
          ondblclick={() => onReveal(f.id)}
          oncontextmenu={(e) => menu(e, i)}
        >
          <div class="name">
            <span class="ficon"><Icon name="file" /></span>
            <span class="label">{f.name}</span>
          </div>
          <div class="center"><TagDots tags={f.tags} /></div>
          <!-- ‎: mantém as barras no lugar certo com o texto cortado pela esquerda -->
          <div class="muted folder">{`‎${f.folder}‎`}</div>
          <div class="right num size">{bytes(f.alloc)}</div>
          <div class="right num muted">{date(f.mtime)}</div>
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
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 4px 0 10px;
    border-radius: 13px;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .chip button {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: inherit;
  }
  .chip button:hover {
    background: var(--accent-soft);
  }
  /* Nome | Tags | Pasta | Tamanho | Modificado */
  .cols {
    grid-template-columns: minmax(200px, 1.1fr) 64px minmax(160px, 1.4fr) 92px 104px;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .ficon {
    display: grid;
    place-items: center;
    width: 18px;
    flex: none;
    color: var(--faint);
  }
  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .folder {
    direction: rtl;
    text-align: left;
  }
  .size {
    font-weight: 550;
  }
</style>
