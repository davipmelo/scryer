<script lang="ts">
  // Aba Estatísticas: números e gráficos sobre a pasta varrida.
  import type { Stats, Summary } from "./api";
  import { bytes, count, pct, plural, TAG_COLORS, TAG_ORDER } from "./format";
  import BarList, { type BarItem } from "./BarList.svelte";
  import Icon from "./Icon.svelte";

  let {
    stats,
    summary,
    onShowInTree,
    onOpenExt,
    onFilterTag,
  }: {
    stats: Stats;
    summary: Summary;
    onShowInTree: (id: number) => void;
    onOpenExt: (ext: string) => void;
    onFilterTag: (color: number) => void;
  } = $props();

  // Categorias: paleta validada para o fundo escuro (ordem fixa, "Outros" em cinza neutro).
  const CAT_COLORS = ["#3987e5", "#d95926", "#199e70", "#c98500", "#d55181", "#0ca30c", "#9085e9", "#5f5f66"];

  let tip = $state<{ x: number; y: number; lines: string[] } | null>(null);
  function onTip(e: MouseEvent | null, lines?: string[]) {
    tip = e && lines ? { x: e.clientX, y: e.clientY, lines } : null;
  }

  const total = $derived(Math.max(1, stats.alloc));
  const share = (v: number) => pct(v / total);

  // disco: esta pasta | resto usado | livre
  const disk = $derived.by(() => {
    const t = summary.disk_total;
    if (!t) return null;
    const used = t - summary.disk_free;
    const here = Math.min(stats.alloc, used);
    return { t, here, rest: Math.max(0, used - here), free: summary.disk_free };
  });

  const cats = $derived(
    stats.categories
      .map((c, i) => ({ ...c, color: CAT_COLORS[i] }))
      .filter((c) => c.alloc > 0),
  );

  const topItems = $derived<BarItem[]>([
    ...stats.top_items.map((it) => ({
      key: String(it.id),
      label: it.name,
      value: it.alloc,
      valueText: bytes(it.alloc),
      detail: share(it.alloc),
      swatch: it.color ? TAG_COLORS[it.color] : undefined,
      tip: [it.name, `${bytes(it.alloc)} · ${share(it.alloc)} do total`, it.is_dir ? "Pasta — clique para ver na árvore" : "Arquivo — clique para ver na árvore"],
    })),
    ...(stats.top_rest > 0
      ? [{ key: "rest", label: "Outros itens", value: stats.top_rest, valueText: bytes(stats.top_rest), detail: share(stats.top_rest), muted: true }]
      : []),
  ]);

  function buckets(list: { label: string; count: number; alloc: number }[]): BarItem[] {
    return list.map((b) => ({
      key: b.label,
      label: b.label,
      value: b.alloc,
      valueText: bytes(b.alloc),
      detail: plural(b.count, "arquivo", "arquivos"),
      tip: [b.label, `${bytes(b.alloc)} · ${share(b.alloc)} do total`, plural(b.count, "arquivo", "arquivos")],
    }));
  }

  const exts = $derived<BarItem[]>(
    stats.extensions.map((b) => ({
      key: b.label,
      label: b.label ? `.${b.label}` : "sem extensão",
      value: b.alloc,
      valueText: bytes(b.alloc),
      detail: plural(b.count, "arquivo", "arquivos"),
      tip: [b.label ? `.${b.label}` : "Sem extensão", `${bytes(b.alloc)} · ${share(b.alloc)} do total`, plural(b.count, "arquivo", "arquivos"), "Clique para ver os maiores"],
    })),
  );

  const tagBars = $derived<BarItem[]>(
    TAG_ORDER.filter((t) => stats.tags[t.color]?.count > 0).map((t) => {
      const b = stats.tags[t.color];
      return {
        key: String(t.color),
        label: t.name,
        value: b.alloc,
        valueText: bytes(b.alloc),
        detail: plural(b.count, "item", "itens"),
        color: TAG_COLORS[t.color],
        swatch: TAG_COLORS[t.color],
        tip: [`Tag ${t.name}`, `${bytes(b.alloc)} · ${share(b.alloc)} do total`, plural(b.count, "item", "itens"), "Clique para filtrar por esta tag"],
      };
    }),
  );

  // anos: colunas
  const yearMax = $derived(Math.max(1, ...stats.years.map((y) => y.alloc)));
  const yearTicks = $derived([1, 0.5].map((f) => ({ f, label: bytes(yearMax * f) })));
</script>

<div class="stats">
  <!-- números principais -->
  <section class="tiles">
    <div class="tile hero">
      <small>Ocupa no disco</small>
      <b class="num">{bytes(stats.alloc)}</b>
      <span class="num">{bytes(stats.size)} em arquivos</span>
    </div>
    <div class="tile">
      <small>Arquivos</small>
      <b class="num">{count(stats.files)}</b>
      <span class="num">{count(stats.empty_files)} vazios (0 bytes)</span>
    </div>
    <div class="tile">
      <small>Pastas</small>
      <b class="num">{count(stats.dirs)}</b>
      <span class="num">{count(stats.empty_dirs)} vazias</span>
    </div>
    <div class="tile">
      <small>Média por arquivo</small>
      <b class="num">{bytes(stats.avg_file)}</b>
      <span class="num">metade tem até {bytes(stats.median_file)}</span>
    </div>
    <div class="tile">
      <small>Maior arquivo</small>
      <b class="num">{stats.largest_file ? bytes(stats.largest_file.alloc) : "—"}</b>
      {#if stats.largest_file}
        {@const lf = stats.largest_file}
        <button class="link" title={lf.name} onclick={() => onShowInTree(lf.id)}>{lf.name}</button>
      {/if}
    </div>
    <div class="tile">
      <small>Profundidade</small>
      <b class="num">{plural(stats.max_depth, "nível", "níveis")}</b>
      <span class="num">
        {plural(stats.tagged, "item com tag", "itens com tag")}{stats.errors ? ` · ${count(stats.errors)} sem acesso` : ""}
      </span>
    </div>
  </section>

  {#if disk}
    <section class="card">
      <header><h3>Uso do disco</h3><span>{bytes(disk.t)} no total</span></header>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="stack big">
        <i
          style:flex-grow={disk.here}
          style:background="var(--accent)"
          onmousemove={(e) => onTip(e, ["Esta pasta", `${bytes(disk.here)} · ${pct(disk.here / disk.t)} do disco`])}
          onmouseleave={() => onTip(null)}
        ></i>
        <i
          style:flex-grow={disk.rest}
          style:background="#5f5f66"
          onmousemove={(e) => onTip(e, ["Outros dados no disco", `${bytes(disk.rest)} · ${pct(disk.rest / disk.t)} do disco`])}
          onmouseleave={() => onTip(null)}
        ></i>
        <i
          class="free"
          style:flex-grow={disk.free}
          onmousemove={(e) => onTip(e, ["Livre", `${bytes(disk.free)} · ${pct(disk.free / disk.t)} do disco`])}
          onmouseleave={() => onTip(null)}
        ></i>
      </div>
      <div class="legend">
        <span><i style:background="var(--accent)"></i>Esta pasta <b class="num">{bytes(disk.here)}</b> <em class="num">{pct(disk.here / disk.t)}</em></span>
        <span><i style:background="#5f5f66"></i>Outros dados <b class="num">{bytes(disk.rest)}</b> <em class="num">{pct(disk.rest / disk.t)}</em></span>
        <span><i class="free"></i>Livre <b class="num">{bytes(disk.free)}</b> <em class="num">{pct(disk.free / disk.t)}</em></span>
      </div>
    </section>
  {/if}

  <div class="grid">
    <section class="card">
      <header><h3>Por categoria</h3><span>espaço por tipo de conteúdo</span></header>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="stack">
        {#each cats as c (c.label)}
          <i
            style:flex-grow={c.alloc}
            style:background={c.color}
            onmousemove={(e) => onTip(e, [c.label, `${bytes(c.alloc)} · ${share(c.alloc)} do total`, plural(c.count, "arquivo", "arquivos")])}
            onmouseleave={() => onTip(null)}
          ></i>
        {/each}
      </div>
      <div class="catlist">
        {#each cats as c (c.label)}
          <div class="cat">
            <i style:background={c.color}></i>
            <span class="cname">{c.label}</span>
            <b class="num">{bytes(c.alloc)}</b>
            <em class="num">{share(c.alloc)}</em>
            <small class="num">{plural(c.count, "arquivo", "arquivos")}</small>
          </div>
        {/each}
      </div>
    </section>

    <section class="card">
      <header><h3>O que mais ocupa</h3><span>itens direto dentro de “{summary.name || summary.path}”</span></header>
      <BarList items={topItems} {onTip} onPick={(k) => k !== "rest" && onShowInTree(Number(k))} />
    </section>

    <section class="card">
      <header><h3>Tamanho dos arquivos</h3><span>espaço ocupado por faixa de tamanho</span></header>
      <BarList items={buckets(stats.size_buckets.filter((b) => b.count > 0))} {onTip} />
    </section>

    <section class="card">
      <header><h3>Idade</h3><span>espaço por tempo desde a última modificação</span></header>
      <BarList items={buckets(stats.age_buckets)} {onTip} />
    </section>
  </div>

  {#if stats.years.length > 0}
    <section class="card">
      <header><h3>Espaço por ano</h3><span>ano da última modificação de cada arquivo</span></header>
      <div class="cols">
        <div class="axis num">
          {#each yearTicks as t (t.f)}<span style:bottom="{t.f * 100}%">{t.label}</span>{/each}
          <span style:bottom="0%">0</span>
        </div>
        <div class="plot">
          <div class="area">
            {#each yearTicks as t (t.f)}<div class="grid-line" style:bottom="{t.f * 100}%"></div>{/each}
            {#each stats.years as y (y.label)}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="col"
                onmousemove={(e) => onTip(e, [y.label, `${bytes(y.alloc)} · ${share(y.alloc)} do total`, plural(y.count, "arquivo", "arquivos")])}
                onmouseleave={() => onTip(null)}
              >
                <i style:height="{Math.max(y.alloc > 0 ? 1 : 0, (y.alloc / yearMax) * 100)}%"></i>
              </div>
            {/each}
          </div>
          <div class="labels">
            {#each stats.years as y (y.label)}<span class="num">{y.label}</span>{/each}
          </div>
        </div>
      </div>
    </section>
  {/if}

  <div class="grid">
    <section class="card">
      <header><h3>Extensões que mais ocupam</h3><span>clique para ver os maiores arquivos</span></header>
      <BarList items={exts} {onTip} onPick={onOpenExt} />
    </section>

    {#if tagBars.length}
      <section class="card">
        <header><h3>Tags</h3><span>clique para filtrar a árvore</span></header>
        <BarList items={tagBars} {onTip} onPick={(k) => onFilterTag(Number(k))} />
      </section>
    {:else}
      <section class="card empty-card">
        <header><h3>Tags</h3></header>
        <p><Icon name="warning" size={14} /> Nenhum item com tag de cor nesta pasta.</p>
      </section>
    {/if}
  </div>
</div>

{#if tip}
  <div class="tip" style:left="{tip.x + 14}px" style:top="{tip.y + 14}px">
    {#each tip.lines as l, i (i)}<div class:first={i === 0}>{l}</div>{/each}
  </div>
{/if}

<style>
  .stats {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-right: 4px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 12px;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    padding: 14px 16px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
  }
  .tile small {
    color: var(--muted);
    font-size: 12px;
  }
  .tile b {
    font-size: 20px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .tile.hero b {
    color: var(--accent);
  }
  .tile span,
  .tile .link {
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    cursor: pointer;
  }
  .link:hover {
    color: var(--accent);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
    gap: 12px;
  }
  .card {
    padding: 14px 16px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    min-width: 0;
  }
  .card header {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin-bottom: 12px;
  }
  .card h3 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 650;
  }
  .card header span {
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty-card p {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--muted);
  }

  /* barras empilhadas: 2px de espaço entre os pedaços */
  .stack {
    display: flex;
    gap: 2px;
    height: 14px;
    border-radius: 4px;
    overflow: hidden;
    margin-bottom: 12px;
  }
  .stack.big {
    height: 18px;
  }
  .stack i {
    flex-basis: 0;
    min-width: 2px;
  }
  .stack i:hover {
    filter: brightness(1.15);
  }
  .free {
    background: var(--bar-track);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 22px;
    color: var(--muted);
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }
  .legend i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  .legend b {
    color: var(--text);
    font-weight: 600;
  }
  .legend em,
  .cat em {
    font-style: normal;
    color: var(--muted);
  }
  .catlist {
    display: flex;
    flex-direction: column;
  }
  .cat {
    display: grid;
    grid-template-columns: 9px 1fr 80px 52px 110px;
    align-items: center;
    gap: 10px;
    height: 26px;
  }
  .cat i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  .cat b {
    text-align: right;
    font-weight: 600;
  }
  .cat em {
    text-align: right;
  }
  .cat small {
    text-align: right;
    color: var(--muted);
    font-size: 12px;
  }

  /* colunas por ano */
  .cols {
    display: grid;
    grid-template-columns: 64px 1fr;
    gap: 8px;
    height: 210px;
  }
  .axis {
    position: relative;
    margin-bottom: 22px;
    color: var(--faint);
    font-size: 11px;
  }
  .axis span {
    position: absolute;
    right: 0;
    transform: translateY(50%);
  }
  .plot {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .area {
    position: relative;
    flex: 1;
    display: flex;
    gap: 6px;
    border-bottom: 1px solid var(--line-strong);
  }
  .grid-line {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 1px dashed var(--line);
  }
  .col {
    position: relative;
    flex: 1;
    min-width: 0;
    border-radius: 4px 4px 0 0;
  }
  .col:hover {
    background: var(--hover);
  }
  .col i {
    position: absolute;
    left: 15%;
    right: 15%;
    bottom: 0;
    border-radius: 4px 4px 0 0;
    background: var(--accent);
  }
  .col:hover i {
    filter: brightness(1.15);
  }
  .labels {
    display: flex;
    gap: 6px;
    height: 22px;
    align-items: flex-end;
  }
  .labels span {
    flex: 1;
    min-width: 0;
    text-align: center;
    color: var(--muted);
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tip {
    position: fixed;
    z-index: 80;
    padding: 8px 10px;
    border: 1px solid var(--line-strong);
    border-radius: 8px;
    background: var(--panel-2);
    box-shadow: var(--shadow-pop);
    color: var(--muted);
    font-size: 12px;
    pointer-events: none;
    white-space: nowrap;
  }
  .tip .first {
    color: var(--text);
    font-weight: 600;
  }
</style>
