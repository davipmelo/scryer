<script lang="ts">
  // Barra fixa na parte de baixo: dados do que está selecionado (um item, vários ou tipos de arquivo).
  import { api, type SelStats, type Summary, type TypeRow } from "./api";
  import { bytes, count, date, dateLong, folderColor, middle, pct, plural } from "./format";
  import Icon from "./Icon.svelte";
  import TagDots from "./TagDots.svelte";

  let {
    summary,
    ids,
    types,
    typesTotal,
  }: {
    summary: Summary;
    /** itens selecionados na Árvore ou em Maiores arquivos (null na aba Tipos) */
    ids: number[] | null;
    types: TypeRow[];
    typesTotal: number;
  } = $props();

  let stats = $state<SelStats | null>(null);
  let req = 0;

  $effect(() => {
    const sel = ids;
    if (!sel || sel.length === 0) {
      stats = null;
      return;
    }
    const n = ++req;
    // espera um instante: seleção com Shift + setas muda muito rápido
    const t = setTimeout(async () => {
      const s = await api.selectionStats(sel);
      if (n === req) stats = s;
    }, 40);
    return () => clearTimeout(t);
  });

  const diskPct = (alloc: number) => (summary.disk_total > 0 ? alloc / summary.disk_total : 0);
  const typeAlloc = $derived(types.reduce((a, t) => a + t.alloc, 0));
  const typeCount = $derived(types.reduce((a, t) => a + t.count, 0));
  const hidden = $derived(ids && stats ? ids.length - stats.count : 0);
</script>

<footer class="status">
  {#if ids === null}
    {#if types.length}
      <div class="title">
        <span class="ticon"><Icon name="types" size={16} /></span>
        <b>{types.length === 1 ? (types[0].ext ? `.${types[0].ext}` : "Sem extensão") : `${types.length} tipos selecionados`}</b>
        {#if types.length > 1}
          <span class="sub">{types.map((t) => (t.ext ? `.${t.ext}` : "sem extensão")).join(", ")}</span>
        {/if}
      </div>
      <div class="kvs">
        <span class="kv"><small>Ocupa</small><b class="num">{bytes(typeAlloc)}</b></span>
        <span class="kv"><small>Arquivos</small><b class="num">{count(typeCount)}</b></span>
        <span class="kv"><small>Do total varrido</small><b class="num">{pct(typesTotal ? typeAlloc / typesTotal : 0)}</b></span>
        <span class="kv"><small>Do disco</small><b class="num">{pct(diskPct(typeAlloc))}</b></span>
      </div>
    {:else}
      <div class="empty">Nenhum tipo selecionado. Use {"⌘"}/Ctrl ou Shift para selecionar vários.</div>
    {/if}
  {:else if stats && stats.item}
    {@const it = stats.item}
    <div class="title">
      {#if it.is_dir}
        <span class="ticon" style:color={folderColor(it.tags) ?? "var(--folder)"}><Icon name="folder" size={17} /></span>
      {:else}
        <span class="ticon file"><Icon name="file" size={16} /></span>
      {/if}
      <b>{it.name}</b>
      <TagDots tags={it.tags} />
      <span class="sub path" title={it.path}>{middle(it.path, 110)}</span>
    </div>
    <div class="kvs">
      <span class="kv"><small>Ocupa no disco</small><b class="num">{bytes(stats.alloc)}</b></span>
      {#if Math.abs(stats.size - stats.alloc) > stats.alloc * 0.01}
        <span class="kv"><small>Tamanho dos arquivos</small><b class="num">{bytes(stats.size)}</b></span>
      {/if}
      {#if it.id !== 0}
        <span class="kv"><small>Da pasta</small><b class="num">{pct(it.pct_parent)}</b></span>
      {/if}
      <span class="kv"><small>Do total varrido</small><b class="num">{pct(stats.pct_total)}</b></span>
      <span class="kv"><small>Do disco</small><b class="num">{pct(diskPct(stats.alloc))}</b></span>
      {#if it.is_dir}
        <span class="kv"><small>Arquivos</small><b class="num">{count(stats.files)}</b></span>
        <span class="kv"><small>Subpastas</small><b class="num">{count(stats.dirs)}</b></span>
      {:else}
        <span class="kv"><small>Tipo</small><b>{it.ext ? `.${it.ext}` : "sem extensão"}</b></span>
      {/if}
      <span class="kv" title={dateLong(it.created)}><small>Criado</small><b class="num">{date(it.created)}</b></span>
      <span class="kv" title={dateLong(it.mtime)}><small>{it.is_dir ? "Última alteração" : "Modificado"}</small><b class="num">{date(it.mtime)}</b></span>
      {#if it.tags.length}
        <span class="kv"><small>Tags</small><b>{it.tags.map((t) => t.name).join(", ")}</b></span>
      {/if}
      {#if it.unreadable}
        <span class="kv warn"><small>Aviso</small><b>Sem permissão para ler</b></span>
      {/if}
    </div>
  {:else if stats}
    <div class="title">
      <span class="ticon"><Icon name="list" size={16} /></span>
      <b>{count(stats.count)} itens selecionados</b>
      <span class="sub">
        {plural(stats.sel_dirs, "pasta", "pastas")}, {plural(stats.sel_files, "arquivo", "arquivos")}
        {#if hidden > 0}
          · {plural(hidden, "item já está dentro", "itens já estão dentro")} de outra pasta selecionada e não {hidden === 1 ? "conta" : "contam"} de novo
        {/if}
      </span>
    </div>
    <div class="kvs">
      <span class="kv"><small>Ocupam no disco</small><b class="num">{bytes(stats.alloc)}</b></span>
      <span class="kv"><small>Do total varrido</small><b class="num">{pct(stats.pct_total)}</b></span>
      <span class="kv"><small>Do disco</small><b class="num">{pct(diskPct(stats.alloc))}</b></span>
      <span class="kv"><small>Arquivos</small><b class="num">{count(stats.files)}</b></span>
      {#if stats.dirs > 0}
        <span class="kv"><small>Subpastas</small><b class="num">{count(stats.dirs)}</b></span>
      {/if}
      {#if stats.largest}
        <span class="kv"><small>Maior</small><b>{middle(stats.largest.name, 34)} <i class="num">{bytes(stats.largest.alloc)}</i></b></span>
      {/if}
      {#if stats.oldest}
        <span class="kv"><small>Alterado há mais tempo</small><b>{middle(stats.oldest.name, 30)} <i class="num">{date(stats.oldest.mtime)}</i></b></span>
      {/if}
    </div>
  {:else}
    <div class="empty">Nada selecionado. Use {"⌘"}/Ctrl ou Shift para selecionar vários itens.</div>
  {/if}
</footer>

<style>
  .status {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 5px;
    height: 62px;
    padding: 0 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
    flex: none;
    overflow: hidden;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    white-space: nowrap;
  }
  .title b {
    font-weight: 650;
    overflow: hidden;
    text-overflow: ellipsis;
    flex: none;
    max-width: 45%;
  }
  .title :global(.dots) {
    margin-left: 0;
    padding-left: 0;
  }
  .ticon {
    color: var(--muted);
  }
  .ticon.file {
    color: var(--faint);
  }
  .sub {
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .path {
    color: var(--faint);
    font-size: 12px;
  }
  .kvs {
    display: flex;
    align-items: baseline;
    gap: 22px;
    white-space: nowrap;
    overflow: hidden;
    min-width: 0;
  }
  .kv {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
  }
  .kv small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .kv b {
    font-weight: 600;
  }
  .kv b i {
    font-style: normal;
    color: var(--accent);
    margin-left: 3px;
  }
  .kv.warn b {
    color: var(--warn);
  }
  .empty {
    color: var(--faint);
  }
</style>
