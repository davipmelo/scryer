<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { api, type Row, type SortKey } from "./api";
  import { bytes, count, date, dateLong, folderColor, isMac, pct, plural } from "./format";
  import Icon from "./Icon.svelte";
  import TagDots from "./TagDots.svelte";

  let {
    focus,
    tagFilter,
    onMenu,
    onReveal,
    onSelection,
  }: {
    /** pedido para mostrar um item na árvore */
    focus: { id: number; n: number } | null;
    /** cores de tag para filtrar (bits 1..7; 0 = sem filtro) */
    tagFilter: number;
    onMenu: (e: MouseEvent, row: Row, ids: number[]) => void;
    onReveal: (id: number) => void;
    /** ids selecionados e o item com o cursor (o último clicado) */
    onSelection: (ids: number[], cursor: number | null) => void;
  } = $props();

  const RH = 30;
  const NO_PARENT = 4294967295;

  let body = $state<HTMLDivElement>();
  let height = $state(500);
  let scrollTop = $state(0);
  let total = $state(0);
  let tick = $state(0); // muda quando chegam linhas novas
  let sort = $state<SortKey>("size");
  let desc = $state(true);

  // seleção: por id (não muda quando a árvore abre/fecha); cursor e âncora também por id
  let selected = $state<Set<number>>(new Set());
  let cursorId = $state<number | null>(null);
  let cursorIndex = $state(-1);
  let anchorId: number | null = null;

  let cache = new Map<number, Row>();
  let gen = 0; // cada mudança de estrutura invalida respostas antigas
  let pending = new Set<string>();

  const first = $derived(Math.max(0, Math.floor(scrollTop / RH) - 6));
  const last = $derived(Math.min(total, Math.ceil((scrollTop + height) / RH) + 6));

  const visible = $derived.by(() => {
    tick;
    const out: { i: number; row: Row | undefined }[] = [];
    for (let i = first; i < last; i++) out.push({ i, row: cache.get(i) });
    return out;
  });

  async function fetchRange(start: number, end: number) {
    start = Math.max(0, start);
    if (end <= start) return;
    const key = `${gen}:${start}`;
    if (pending.has(key)) return;
    pending.add(key);
    const g = gen;
    try {
      const page = await api.rows(start, end - start);
      if (g !== gen) return;
      total = page.total;
      page.rows.forEach((r, k) => cache.set(start + k, r));
      tick++;
    } finally {
      pending.delete(key);
    }
  }

  // busca as linhas que faltam na janela visível (com folga)
  $effect(() => {
    const a = first;
    const b = last;
    tick;
    untrack(() => {
      for (let i = a; i < b; i++) {
        if (!cache.has(i)) {
          fetchRange(i - 60, b + 120);
          break;
        }
      }
    });
  });

  /** A estrutura mudou (abriu, fechou, ordenou): esquece as linhas e busca de novo. */
  async function restructure(newTotal: number) {
    gen++;
    cache.clear();
    pending.clear();
    total = newTotal;
    if (cursorId != null) {
      const idx = await api.indexOf(cursorId);
      cursorIndex = idx ?? -1;
    }
    await fetchRange(first - 60, last + 120);
  }

  async function rowAt(i: number): Promise<Row | undefined> {
    if (i < 0 || i >= total) return undefined;
    if (!cache.has(i)) await fetchRange(i - 30, i + 60);
    return cache.get(i);
  }

  function emit() {
    onSelection([...selected], cursorId);
  }

  function setCursor(i: number, id: number, scroll = true) {
    cursorIndex = i;
    cursorId = id;
    if (scroll) scrollIntoView(i);
  }

  /** Seleciona só um item (clique simples, setas sem Shift). */
  async function selectOnly(i: number, scroll = true) {
    const r = await rowAt(i);
    if (!r) return;
    selected = new Set([r.id]);
    anchorId = r.id;
    setCursor(i, r.id, scroll);
    emit();
  }

  /** Seleciona da âncora até `i` (Shift). Com `add`, soma à seleção que já existe. */
  async function selectRange(i: number, add: boolean) {
    const r = await rowAt(i);
    if (!r) return;
    let a = anchorId != null ? await api.indexOf(anchorId) : null;
    if (a == null) {
      a = i;
      anchorId = r.id;
    }
    const ids = await api.idsInRange(Math.min(a, i), Math.max(a, i) + 1);
    selected = add ? new Set([...selected, ...ids]) : new Set(ids);
    setCursor(i, r.id);
    emit();
  }

  function toggleOne(i: number, row: Row) {
    const s = new Set(selected);
    if (s.has(row.id)) s.delete(row.id);
    else s.add(row.id);
    selected = s;
    anchorId = row.id;
    setCursor(i, row.id, false);
    emit();
  }

  async function selectAll() {
    selected = new Set(await api.idsInRange(0, total));
    emit();
  }

  function scrollIntoView(i: number, center = false) {
    if (!body) return;
    const top = i * RH;
    if (center) {
      body.scrollTop = Math.max(0, top - height / 2 + RH / 2);
    } else if (top < body.scrollTop) {
      body.scrollTop = top;
    } else if (top + RH > body.scrollTop + height) {
      body.scrollTop = top + RH - height;
    }
  }

  async function toggle(row: Row, open?: boolean, deep = false) {
    if (!row.has_kids) return;
    if (deep) await restructure(await api.toggleDeep(row.id, open ?? !row.expanded));
    else await restructure(await api.toggle(row.id, open));
  }

  // filtro por tag: a árvore abre o caminho até os itens com a cor
  let lastFilter = -1;
  $effect(() => {
    const f = tagFilter;
    untrack(async () => {
      if (f === lastFilter) return;
      const first = lastFilter === -1;
      lastFilter = f;
      if (first && f === 0) return;
      await restructure(await api.setTagFilter(f));
      if (body) body.scrollTop = 0;
    });
  });

  async function setSort(key: SortKey) {
    if (sort === key) desc = !desc;
    else {
      sort = key;
      desc = key !== "name";
    }
    await restructure(await api.setSort(sort, desc));
  }

  async function onKey(e: KeyboardEvent) {
    const row = cache.get(cursorIndex);
    const page = Math.max(1, Math.floor(height / RH) - 1);
    const mod = isMac ? e.metaKey : e.ctrlKey;
    const move = (to: number) => {
      e.preventDefault();
      to = Math.max(0, Math.min(total - 1, to));
      if (e.shiftKey) selectRange(to, false);
      else selectOnly(to);
    };
    switch (e.key) {
      case "ArrowDown":
        return move(cursorIndex + 1);
      case "ArrowUp":
        return move(cursorIndex - 1);
      case "PageDown":
        return move(cursorIndex + page);
      case "PageUp":
        return move(cursorIndex - page);
      case "Home":
        return move(0);
      case "End":
        return move(total - 1);
      case "ArrowRight":
        e.preventDefault();
        if (row?.has_kids && !row.expanded) toggle(row, true);
        else if (row?.expanded) selectOnly(cursorIndex + 1);
        break;
      case "ArrowLeft":
        e.preventDefault();
        if (row?.expanded && row.has_kids) toggle(row, false);
        else if (row && row.parent !== NO_PARENT) {
          const idx = await api.indexOf(row.parent);
          if (idx != null) selectOnly(idx);
        }
        break;
      case "Enter":
        e.preventDefault();
        if (row?.has_kids) toggle(row);
        else if (row) onReveal(row.id);
        break;
      case "Escape":
        if (cursorIndex >= 0) selectOnly(cursorIndex, false);
        break;
      case "a":
      case "A":
        if (mod) {
          e.preventDefault();
          selectAll();
        }
        break;
    }
  }

  function onRowClick(e: MouseEvent, i: number, row: Row) {
    if ((e.target as HTMLElement).closest(".chev")) {
      // Option/Alt + clique abre ou fecha tudo dentro, como no Finder
      toggle(row, undefined, e.altKey);
      return;
    }
    const mod = isMac ? e.metaKey : e.ctrlKey;
    if (e.shiftKey) selectRange(i, mod);
    else if (mod) toggleOne(i, row);
    else selectOnly(i, false);
  }

  function onRowDbl(e: MouseEvent, row: Row) {
    if ((e.target as HTMLElement).closest(".chev")) return;
    if (row.has_kids) toggle(row);
    else if (!row.is_dir) onReveal(row.id);
  }

  function onRowMenu(e: MouseEvent, i: number, row: Row) {
    e.preventDefault();
    if (!selected.has(row.id)) {
      selected = new Set([row.id]);
      anchorId = row.id;
    }
    setCursor(i, row.id, false);
    emit();
    onMenu(e, row, [...selected]);
  }

  // "mostrar na árvore"
  $effect(() => {
    const f = focus;
    if (!f) return;
    untrack(async () => {
      const idx = await api.revealInTree(f.id);
      const s = await api.summary();
      if (!s) return;
      cursorId = f.id;
      selected = new Set([f.id]);
      anchorId = f.id;
      await restructure(s.rows);
      if (idx != null) {
        cursorIndex = idx;
        scrollIntoView(idx, true);
        body?.focus();
      }
      emit();
    });
  });

  onMount(() => {
    const ro = new ResizeObserver(() => {
      if (body) height = body.clientHeight;
    });
    if (body) ro.observe(body);
    api.summary().then(async (s) => {
      if (s && !focus) {
        await restructure(s.rows);
        selectOnly(0, false);
      }
    });
    body?.focus();
    return () => ro.disconnect();
  });

  function sortMark(key: SortKey) {
    return sort === key ? (desc ? "↓" : "↑") : "";
  }

  function tip(r: Row) {
    const lines = [`Ocupa no disco: ${bytes(r.alloc)}`, `Tamanho dos arquivos: ${bytes(r.size)}`];
    if (r.is_dir) lines.push(`${plural(r.files, "arquivo", "arquivos")} · ${plural(r.dirs, "pasta", "pastas")}`);
    lines.push(`Modificado: ${dateLong(r.mtime)}`);
    if (r.tags.length) lines.push(`Tags: ${r.tags.map((t) => t.name).join(", ")}`);
    if (r.unreadable) lines.push("Sem permissão para ler esta pasta");
    return lines.join("\n");
  }
</script>

<div class="table">
  <div class="thead cols">
    <button class:on={sort === "name"} onclick={() => setSort("name")}>Nome <span class="arrow">{sortMark("name")}</span></button>
    <button class="center" class:on={sort === "tag"} onclick={() => setSort("tag")} title="Ordenar pela cor da tag">
      Tags <span class="arrow">{sortMark("tag")}</span>
    </button>
    <button class="right" class:on={sort === "size"} onclick={() => setSort("size")}><span class="arrow">{sortMark("size")}</span> Tamanho</button>
    <button class="right" class:on={sort === "size"} onclick={() => setSort("size")}>% da pasta</button>
    <button class="right" class:on={sort === "files"} onclick={() => setSort("files")}><span class="arrow">{sortMark("files")}</span> Arquivos</button>
    <button class="right" class:on={sort === "modified"} onclick={() => setSort("modified")}><span class="arrow">{sortMark("modified")}</span> Modificado</button>
  </div>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="tbody"
    bind:this={body}
    tabindex="0"
    role="tree"
    aria-multiselectable="true"
    onscroll={() => (scrollTop = body!.scrollTop)}
    onkeydown={onKey}
  >
    <div class="spacer" style:height="{total * RH}px">
      {#each visible as { i, row } (i)}
        {#if row}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            class="tr cols"
            class:sel={selected.has(row.id)}
            class:cur={i === cursorIndex && selected.size > 1}
            class:root={row.id === 0}
            style:top="{i * RH}px"
            role="treeitem"
            aria-selected={selected.has(row.id)}
            tabindex="-1"
            title={tip(row)}
            onclick={(e) => onRowClick(e, i, row)}
            ondblclick={(e) => onRowDbl(e, row)}
            oncontextmenu={(e) => onRowMenu(e, i, row)}
          >
            <div class="name" style:padding-left="{row.depth * 18}px">
              <span class="chev" class:open={row.expanded} class:hidden={!row.has_kids}>
                <Icon name="chevron" size={14} />
              </span>
              <span class="ficon">
                {#if row.unreadable}
                  <span class="warn"><Icon name="warning" size={16} /></span>
                {:else if row.is_dir}
                  <span style:color={folderColor(row.tags) ?? "var(--folder)"}><Icon name="folder" size={17} /></span>
                {:else}
                  <span class="file"><Icon name="file" size={16} /></span>
                {/if}
              </span>
              <span class="label" class:muted={row.unreadable}>{row.name}</span>
            </div>
            <div class="center"><TagDots tags={row.tags} /></div>
            <div class="right num size">{bytes(row.alloc)}</div>
            <div class="pctcell">
              <span class="bar"><i style:width="{Math.min(1, row.pct) * 100}%"></i></span>
              <span class="num muted">{pct(row.pct)}</span>
            </div>
            <div class="right num muted">{row.is_dir ? count(row.files) : "—"}</div>
            <div class="right num muted">{date(row.mtime)}</div>
          </div>
        {:else}
          <div class="tr cols placeholder" style:top="{i * RH}px"></div>
        {/if}
      {/each}
    </div>
  </div>
</div>

<style>
  /* mesmas colunas no cabeçalho e nas linhas: Nome | Tags | Tamanho | % da pasta | Arquivos | Modificado */
  .cols {
    grid-template-columns: minmax(220px, 1fr) 64px 92px 168px 88px 104px;
  }
  .spacer {
    position: relative;
  }
  .tr {
    position: absolute;
    left: 0;
    right: 0;
  }
  .tr.cur {
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .tr.root .label {
    font-weight: 600;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .chev {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 4px;
    color: var(--faint);
    transition: transform 0.12s;
    flex: none;
  }
  .chev:hover {
    background: var(--hover);
    color: var(--text);
  }
  .chev.open {
    transform: rotate(90deg);
  }
  .chev.hidden {
    visibility: hidden;
  }
  /* caixa de tamanho fixo: pastas, arquivos e avisos começam o nome no mesmo ponto */
  .ficon {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    flex: none;
  }
  .ficon .file {
    color: var(--faint);
  }
  .ficon .warn {
    color: var(--warn);
  }
  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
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
