<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { api, type Row, type SortKey } from "./api";
  import { bytes, count, date, dateLong, isMac, pct, plural } from "./format";
  import Icon from "./Icon.svelte";

  let {
    rev,
    focus,
    onMenu,
    onTrash,
    onReveal,
    onSelect,
  }: {
    /** muda quando a árvore muda por fora (itens apagados) */
    rev: number;
    /** pedido para mostrar um item na árvore */
    focus: { id: number; n: number } | null;
    onMenu: (e: MouseEvent, row: Row) => void;
    onTrash: (row: Row) => void;
    onReveal: (row: Row) => void;
    onSelect: (row: Row | null) => void;
  } = $props();

  const RH = 30;
  const NO_PARENT = 4294967295;
  const LEVELS = [1, 2, 3, 4, 5];

  let body = $state<HTMLDivElement>();
  let height = $state(500);
  let scrollTop = $state(0);
  let total = $state(0);
  let tick = $state(0); // muda quando chegam linhas novas
  let level = $state(1); // 0 = tudo, -1 = abriu/fechou à mão
  let sort = $state<SortKey>("size");
  let desc = $state(true);
  let selId = $state<number | null>(null);
  let selIndex = $state(-1);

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

  /** A estrutura mudou (abriu, fechou, ordenou, apagou): esquece as linhas e busca de novo. */
  async function restructure(newTotal: number, keepId: number | null = selId) {
    gen++;
    cache.clear();
    pending.clear();
    total = newTotal;
    if (keepId != null) {
      const idx = await api.indexOf(keepId);
      if (idx != null) {
        selIndex = idx;
      } else {
        selId = null;
        selIndex = Math.min(selIndex, total - 1);
        const r = selIndex >= 0 ? await rowAt(selIndex) : undefined;
        if (r) selId = r.id;
      }
    }
    await fetchRange(first - 60, last + 120);
    emitSelect();
  }

  async function rowAt(i: number): Promise<Row | undefined> {
    if (i < 0 || i >= total) return undefined;
    if (!cache.has(i)) await fetchRange(i - 30, i + 60);
    return cache.get(i);
  }

  function emitSelect() {
    onSelect(selIndex >= 0 ? (cache.get(selIndex) ?? null) : null);
  }

  async function select(i: number, scroll = true) {
    const r = await rowAt(i);
    if (!r) return;
    selIndex = i;
    selId = r.id;
    if (scroll) scrollIntoView(i);
    emitSelect();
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

  async function toggle(row: Row, open?: boolean) {
    if (!row.has_kids) return;
    level = -1;
    await restructure(await api.toggle(row.id, open));
  }

  async function setLevel(l: number) {
    level = l;
    await restructure(await api.setLevel(l));
    if (selIndex >= 0) scrollIntoView(selIndex, true);
  }

  async function setSort(key: SortKey) {
    if (sort === key) desc = !desc;
    else {
      sort = key;
      desc = key !== "name";
    }
    await restructure(await api.setSort(sort, desc));
  }

  async function onKey(e: KeyboardEvent) {
    const row = cache.get(selIndex);
    const page = Math.max(1, Math.floor(height / RH) - 1);
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        select(Math.min(total - 1, selIndex + 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        select(Math.max(0, selIndex - 1));
        break;
      case "PageDown":
        e.preventDefault();
        select(Math.min(total - 1, selIndex + page));
        break;
      case "PageUp":
        e.preventDefault();
        select(Math.max(0, selIndex - page));
        break;
      case "Home":
        e.preventDefault();
        select(0);
        break;
      case "End":
        e.preventDefault();
        select(total - 1);
        break;
      case "ArrowRight":
        e.preventDefault();
        if (row?.has_kids && !row.expanded) toggle(row, true);
        else if (row?.expanded) select(selIndex + 1);
        break;
      case "ArrowLeft":
        e.preventDefault();
        if (row?.expanded && row.has_kids) toggle(row, false);
        else if (row && row.parent !== NO_PARENT) {
          const idx = await api.indexOf(row.parent);
          if (idx != null) select(idx);
        }
        break;
      case "Enter":
        e.preventDefault();
        if (row?.has_kids) toggle(row);
        else if (row) onReveal(row);
        break;
      case "Delete":
      case "Backspace":
        if (row && row.id !== 0 && (e.key === "Delete" || (isMac && e.metaKey))) {
          e.preventDefault();
          onTrash(row);
        }
        break;
    }
  }

  function onRowClick(e: MouseEvent, i: number, row: Row) {
    selIndex = i;
    selId = row.id;
    emitSelect();
    if ((e.target as HTMLElement).closest(".chev")) toggle(row);
  }

  function onRowDbl(e: MouseEvent, row: Row) {
    if ((e.target as HTMLElement).closest(".chev")) return;
    if (row.has_kids) toggle(row);
    else if (!row.is_dir) onReveal(row);
  }

  function onRowMenu(e: MouseEvent, i: number, row: Row) {
    e.preventDefault();
    selIndex = i;
    selId = row.id;
    emitSelect();
    onMenu(e, row);
  }

  // itens apagados
  $effect(() => {
    rev;
    untrack(async () => {
      if (rev > 0) {
        const s = await api.summary();
        if (s) restructure(s.rows);
      }
    });
  });

  // "mostrar na árvore"
  $effect(() => {
    const f = focus;
    if (!f) return;
    untrack(async () => {
      level = -1;
      const idx = await api.revealInTree(f.id);
      const s = await api.summary();
      if (!s) return;
      selId = f.id;
      await restructure(s.rows, f.id);
      if (idx != null) {
        selIndex = idx;
        scrollIntoView(idx, true);
        body?.focus();
        emitSelect();
      }
    });
  });

  onMount(() => {
    const ro = new ResizeObserver(() => {
      if (body) height = body.clientHeight;
    });
    if (body) ro.observe(body);
    api.summary().then((s) => {
      if (s) {
        restructure(s.rows, null).then(() => select(0, false));
      }
    });
    body?.focus();
    return () => ro.disconnect();
  });

  function sortMark(key: SortKey) {
    return sort === key ? (desc ? "↓" : "↑") : "";
  }

  function tip(r: Row) {
    const lines = [
      `Ocupa no disco: ${bytes(r.alloc)}`,
      `Tamanho dos arquivos: ${bytes(r.size)}`,
    ];
    if (r.is_dir) lines.push(`${plural(r.files, "arquivo", "arquivos")} · ${plural(r.dirs, "pasta", "pastas")}`);
    lines.push(`Modificado: ${dateLong(r.mtime)}`);
    if (r.unreadable) lines.push("Sem permissão para ler esta pasta");
    return lines.join("\n");
  }
</script>

<div class="wrap">
  <div class="sub">
    <span class="lbl">Níveis</span>
    <div class="seg">
      {#each LEVELS as l (l)}
        <button class:on={level === l} onclick={() => setLevel(l)}>{l}</button>
      {/each}
      <button class:on={level === 0} onclick={() => setLevel(0)}>Tudo</button>
    </div>
  </div>

  <div class="table">
    <div class="thead cols">
      <button class:on={sort === "name"} onclick={() => setSort("name")}>Nome {sortMark("name")}</button>
      <button class="right" class:on={sort === "size"} onclick={() => setSort("size")}>Tamanho {sortMark("size")}</button>
      <button class:on={sort === "size"} onclick={() => setSort("size")}>% da pasta</button>
      <button class="right" class:on={sort === "files"} onclick={() => setSort("files")}>Arquivos {sortMark("files")}</button>
      <button class="right" class:on={sort === "modified"} onclick={() => setSort("modified")}>Modificado {sortMark("modified")}</button>
    </div>

    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="tbody"
      bind:this={body}
      tabindex="0"
      role="tree"
      onscroll={() => (scrollTop = body!.scrollTop)}
      onkeydown={onKey}
    >
      <div class="spacer" style:height="{total * RH}px">
        {#each visible as { i, row } (i)}
          {#if row}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div
              class="tr cols"
              class:sel={i === selIndex}
              class:root={row.id === 0}
              style:top="{i * RH}px"
              role="treeitem"
              aria-selected={i === selIndex}
              tabindex="-1"
              title={tip(row)}
              onclick={(e) => onRowClick(e, i, row)}
              ondblclick={(e) => onRowDbl(e, row)}
              oncontextmenu={(e) => onRowMenu(e, i, row)}
            >
              <div class="name" style:padding-left="{6 + row.depth * 18}px">
                <span class="chev" class:open={row.expanded} class:hidden={!row.has_kids}>
                  <Icon name="chevron" size={14} />
                </span>
                <span class="ficon" class:dir={row.is_dir}>
                  <Icon name={row.unreadable ? "warning" : row.is_dir ? "folder" : "file"} size={16} />
                </span>
                <span class="label" class:muted={row.unreadable}>{row.name}</span>
              </div>
              <div class="right num size">{bytes(row.alloc)}</div>
              <div class="pctcell">
                <span class="bar"><i style:width="{Math.min(1, row.pct) * 100}%"></i></span>
                <span class="num muted">{pct(row.pct)}</span>
              </div>
              <div class="right num muted">{row.is_dir ? count(row.files) : ""}</div>
              <div class="right num muted">{date(row.mtime)}</div>
            </div>
          {:else}
            <div class="tr cols placeholder" style:top="{i * RH}px"></div>
          {/if}
        {/each}
      </div>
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
    gap: 10px;
  }
  .lbl {
    color: var(--muted);
    font-weight: 500;
  }
  .seg button {
    min-width: 32px;
    justify-content: center;
  }
  .cols {
    grid-template-columns: minmax(220px, 1fr) 96px 168px 92px 100px;
  }
  .spacer {
    position: relative;
  }
  .tr {
    position: absolute;
    left: 0;
    right: 0;
  }
  .tr.root .label {
    font-weight: 600;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 4px;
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
  .ficon {
    color: var(--faint);
    margin-right: 4px;
  }
  .ficon.dir {
    color: var(--folder);
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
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
