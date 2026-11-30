<script lang="ts">
  // O Scryer só LÊ: nenhuma ação aqui cria, altera ou apaga arquivos.
  import { onMount } from "svelte";
  import { open, message } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, type Progress, type Stats, type Summary, type TypeRow } from "./lib/api";
  import { bytes, count, duration, fileManager, isMac, middle, plural, TAG_COLORS, TAG_ORDER } from "./lib/format";
  import Icon from "./lib/Icon.svelte";
  import Access from "./lib/Access.svelte";
  import Home from "./lib/Home.svelte";
  import Scanning from "./lib/Scanning.svelte";
  import TreeView from "./lib/TreeView.svelte";
  import FilesView from "./lib/FilesView.svelte";
  import TypesView from "./lib/TypesView.svelte";
  import StatusBar from "./lib/StatusBar.svelte";
  import StatsView from "./lib/StatsView.svelte";

  type Screen = "boot" | "access" | "home" | "scanning" | "results";
  type Tab = "tree" | "files" | "types" | "stats";

  let screen = $state<Screen>("boot");
  let tab = $state<Tab>("tree");
  let summary = $state<Summary | null>(null);
  let progress = $state<Progress | null>(null);
  let focus = $state<{ id: number; n: number } | null>(null);
  let extFilter = $state<string | null>(null);
  let stats = $state<Stats | null>(null);
  /** filtro por cor de tag (bits 1..7) */
  let tagFilter = $state(0);
  let tagMenu = $state(false);
  const tagFilterDots = $derived(TAG_ORDER.filter((t) => tagFilter & (1 << t.color)).map((t) => TAG_COLORS[t.color]));

  // seleção atual (Árvore / Maiores arquivos) e tipos selecionados (aba Tipos)
  let selIds = $state<number[]>([]);
  let cursorId = $state<number | null>(null);
  let selTypes = $state<TypeRow[]>([]);
  let typesTotal = $state(0);

  let menu = $state<{ x: number; y: number; ids: number[]; id: number; name: string; fromList: boolean } | null>(null);
  let toast = $state<{ text: string; kind: "ok" | "error" } | null>(null);
  let dragging = $state(false);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let poll: ReturnType<typeof setInterval> | undefined;

  function showToast(text: string, kind: "ok" | "error" = "ok") {
    toast = { text, kind };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), kind === "error" ? 7000 : 4000);
  }

  function setSelection(ids: number[], cursor: number | null) {
    selIds = ids;
    cursorId = cursor;
  }

  // ---------- varredura ----------

  async function scan(path: string) {
    try {
      await api.startScan(path);
    } catch (e) {
      showToast(String(e), "error");
      return;
    }
    progress = null;
    screen = "scanning";
    clearInterval(poll);
    poll = setInterval(checkProgress, 120);
  }

  async function checkProgress() {
    const p = await api.progress();
    progress = p;
    if (!p || p.running) return;
    clearInterval(poll);
    if (p.error) {
      showToast(p.error, "error");
      screen = summary ? "results" : "home";
    } else if (p.cancelled) {
      screen = summary ? "results" : "home";
    } else {
      summary = await api.summary();
      stats = await api.scanStats();
      tab = "tree";
      extFilter = null;
      tagFilter = 0;
      setSelection([], null);
      screen = "results";
    }
  }

  async function pickFolder() {
    const dir = await open({ directory: true, multiple: false, title: "Escolha a pasta para analisar" });
    if (typeof dir === "string") scan(dir);
  }

  // ---------- ações (só leitura) ----------

  async function revealItem(id: number) {
    try {
      await api.reveal(id);
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function openItem(id: number) {
    try {
      await api.openItem(id);
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function copyPaths(ids: number[]) {
    const paths = await api.pathsOf(ids);
    await navigator.clipboard.writeText(paths.join("\n"));
    showToast(paths.length === 1 ? "Caminho copiado" : `${count(paths.length)} caminhos copiados`);
  }

  function showInTree(id: number) {
    tab = "tree";
    focus = { id, n: (focus?.n ?? 0) + 1 };
  }

  function openMenu(e: MouseEvent, id: number, name: string, ids: number[], fromList: boolean) {
    const w = 236;
    const h = fromList ? 170 : 140;
    menu = {
      x: Math.min(e.clientX, window.innerWidth - w - 8),
      y: Math.min(e.clientY, window.innerHeight - h - 8),
      ids,
      id,
      name,
      fromList,
    };
  }

  function toggleTag(color: number) {
    tagFilter ^= 1 << color;
  }

  function filterOnlyTag(color: number) {
    tagFilter = 1 << color;
    tab = "tree";
  }

  function menuDo(fn: () => void) {
    menu = null;
    fn();
  }

  function errorsHelp() {
    const extra = isMac
      ? "\n\nPara o Scryer conseguir ler tudo, ative-o em Ajustes do Sistema → Privacidade e Segurança → Acesso Total ao Disco."
      : "\n\nPara ler pastas do sistema, abra o Scryer como administrador.";
    message(
      `${plural(summary?.errors ?? 0, "item não pôde ser lido", "itens não puderam ser lidos")} por falta de permissão. O tamanho deles não entra nas somas.${extra}`,
      { title: "Itens sem acesso", kind: "info" },
    );
  }

  const used = $derived(summary && summary.disk_total ? (summary.disk_total - summary.disk_free) / summary.disk_total : 0);

  onMount(() => {
    // no Mac, pede o Acesso Total ao Disco enquanto ele não tiver sido liberado
    (async () => {
      screen = isMac && !(await api.fullDiskAccess()) ? "access" : "home";
    })();

    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const ok = screen === "home" || screen === "results";
        if (e.payload.type === "over" || e.payload.type === "enter") dragging = ok;
        else if (e.payload.type === "leave") dragging = false;
        else if (e.payload.type === "drop") {
          dragging = false;
          if (ok && e.payload.paths.length) scan(e.payload.paths[0]);
        }
      })
      .then((u) => (unlisten = u));

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        menu = null;
        tagMenu = false;
      }
      const mod = isMac ? e.metaKey : e.ctrlKey;
      if (mod && e.key.toLowerCase() === "o") {
        e.preventDefault();
        if (screen === "home" || screen === "results") pickFolder();
      }
      if (mod && e.key.toLowerCase() === "r" && screen === "results" && summary) {
        e.preventDefault();
        scan(summary.path);
      }
    };
    window.addEventListener("keydown", onKey);
    // sem o menu de contexto do navegador
    const noCtx = (e: Event) => e.preventDefault();
    window.addEventListener("contextmenu", noCtx);
    return () => {
      unlisten?.();
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("contextmenu", noCtx);
    };
  });
</script>

<svelte:window
  onpointerdown={(e) => {
    // fecha os menus ao clicar fora deles
    const t = e.target as HTMLElement;
    if (!t.closest(".menu")) menu = null;
    if (!t.closest(".tagpick")) tagMenu = false;
  }}
/>

<main class:mac={isMac}>
  {#if screen === "boot"}
    <div class="drag-only" data-tauri-drag-region></div>
  {:else if screen === "access"}
    <Access
      onGranted={() => {
        screen = "home";
        showToast("Acesso liberado. O Scryer não vai mais pedir permissões.");
      }}
      onSkip={() => (screen = "home")}
    />
  {:else if screen === "home"}
    <Home onScan={scan} onPick={pickFolder} />
  {:else if screen === "scanning"}
    <Scanning {progress} onCancel={() => api.cancelScan()} />
  {:else if summary}
    <div class="results">
      <div class="top">
        <div class="toolbar" data-tauri-drag-region>
          <button class="btn ghost icon-only" title="Início" onclick={() => (screen = "home")}>
            <Icon name="back" />
          </button>
          <div class="title" data-tauri-drag-region>
            <div class="tname" data-tauri-drag-region>{summary.name || summary.path}</div>
            <div class="tpath" data-tauri-drag-region title={summary.path}>{middle(summary.path, 70)}</div>
          </div>

          <div class="seg tabs">
            <button class:on={tab === "tree"} onclick={() => (tab = "tree")}><Icon name="tree" size={14} /> Árvore</button>
            <button class:on={tab === "files"} onclick={() => (tab = "files")}><Icon name="list" size={14} /> Maiores arquivos</button>
            <button class:on={tab === "types"} onclick={() => (tab = "types")}><Icon name="types" size={14} /> Tipos</button>
            <button class:on={tab === "stats"} onclick={() => (tab = "stats")}><Icon name="stats" size={14} /> Estatísticas</button>
          </div>

          <div class="spacer" data-tauri-drag-region></div>
          {#if stats && stats.tagged > 0}
            <div class="tagpick">
              <button
                class="btn"
                class:active={tagFilter !== 0}
                title="Filtrar por tag (Árvore e Maiores arquivos)"
                onclick={() => {
                  tagMenu = !tagMenu;
                  menu = null;
                }}
              >
                <Icon name="tag" size={14} />
                {#if tagFilterDots.length}
                  <span class="fdots">{#each tagFilterDots as c, i (i)}<i style:background={c}></i>{/each}</span>
                {:else}
                  Tags
                {/if}
              </button>
              {#if tagMenu}
                <div class="tagmenu">
                  <div class="mhead">Mostrar só itens com a tag</div>
                  {#each TAG_ORDER as t (t.color)}
                    {@const n = stats.tags[t.color]?.count ?? 0}
                    <button class:on={(tagFilter & (1 << t.color)) !== 0} disabled={n === 0} onclick={() => toggleTag(t.color)}>
                      <span class="check">{(tagFilter & (1 << t.color)) !== 0 ? "✓" : ""}</span>
                      <i style:background={TAG_COLORS[t.color]}></i>
                      <span class="tname">{t.name}</span>
                      <span class="tcount num">{count(n)}</span>
                    </button>
                  {/each}
                  <hr />
                  <button disabled={tagFilter === 0} onclick={() => (tagFilter = 0)}>
                    <span class="check"></span>Limpar filtro
                  </button>
                </div>
              {/if}
            </div>
          {/if}
          <button
            class="btn ghost icon-only"
            title={`Mostrar no ${fileManager}`}
            disabled={tab === "types" || cursorId == null}
            onclick={() => cursorId != null && revealItem(cursorId)}
          >
            <Icon name="reveal" />
          </button>
          <span class="sep"></span>
          <button class="btn" title={`Varrer de novo (${isMac ? "⌘" : "Ctrl+"}R)`} onclick={() => scan(summary!.path)}>
            <Icon name="refresh" size={14} /> Varrer de novo
          </button>
          <button class="btn" title={`Escolher outra pasta (${isMac ? "⌘" : "Ctrl+"}O)`} onclick={pickFolder}>
            <Icon name="open-folder" size={14} /> Abrir…
          </button>
        </div>

        <div class="summary">
          <div class="big">
            <span class="num">{bytes(summary.alloc)}</span>
            <small>ocupados</small>
          </div>
          <div class="facts">
            <span class="num">{plural(summary.files, "arquivo", "arquivos")}</span>
            <span class="dot">·</span>
            <span class="num">{plural(summary.dirs, "pasta", "pastas")}</span>
            <span class="dot">·</span>
            <span class="num">varrido em {duration(summary.elapsed_ms)}</span>
            {#if summary.errors > 0}
              <button class="warnchip" onclick={errorsHelp}>
                <Icon name="warning" size={13} />
                {count(summary.errors)} sem acesso
              </button>
            {/if}
          </div>
          {#if summary.disk_total > 0}
            <div class="disk">
              <div class="disklbl num">
                Disco: <b>{bytes(summary.disk_free)}</b> livres de {bytes(summary.disk_total)}
              </div>
              <span class="bar"><i style:width="{used * 100}%"></i></span>
            </div>
          {/if}
        </div>

        <div class="content">
          {#if tab === "tree"}
            <TreeView
              {focus}
              {tagFilter}
              onMenu={(e, r, ids) => openMenu(e, r.id, r.name, ids, false)}
              onReveal={revealItem}
              onSelection={setSelection}
            />
          {:else if tab === "files"}
            <FilesView
              ext={extFilter}
              {tagFilter}
              onClearExt={() => (extFilter = null)}
              onMenu={(e, f, ids) => openMenu(e, f.id, f.name, ids, true)}
              onReveal={revealItem}
              onSelection={setSelection}
            />
          {:else if tab === "stats"}
            {#if stats}
              <StatsView
                {stats}
                {summary}
                onShowInTree={showInTree}
                onOpenExt={(ext) => {
                  extFilter = ext;
                  tab = "files";
                }}
                onFilterTag={filterOnlyTag}
              />
            {/if}
          {:else}
            <TypesView
              onOpen={(ext) => {
                extFilter = ext;
                tab = "files";
              }}
              onSelection={(t, total) => {
                selTypes = t;
                typesTotal = total;
              }}
            />
          {/if}
        </div>
      </div>

      {#if tab !== "stats"}
        <StatusBar {summary} ids={tab === "types" ? null : selIds} types={selTypes} {typesTotal} />
      {/if}
    </div>
  {/if}

  {#if menu}
    {@const m = menu}
    <div class="menu" style:left="{m.x}px" style:top="{m.y}px" role="menu">
      <div class="mhead">{m.ids.length > 1 ? `${count(m.ids.length)} itens selecionados` : m.name}</div>
      <button role="menuitem" onclick={() => menuDo(() => revealItem(m.id))}>
        <Icon name="reveal" size={15} /> Mostrar no {fileManager}
      </button>
      {#if m.ids.length <= 1}
        <button role="menuitem" onclick={() => menuDo(() => openItem(m.id))}><Icon name="open" size={15} /> Abrir</button>
        {#if m.fromList}
          <button role="menuitem" onclick={() => menuDo(() => showInTree(m.id))}><Icon name="locate" size={15} /> Mostrar na árvore</button>
        {/if}
      {/if}
      <button role="menuitem" onclick={() => menuDo(() => copyPaths(m.ids.length ? m.ids : [m.id]))}>
        <Icon name="copy" size={15} />
        {m.ids.length > 1 ? `Copiar ${count(m.ids.length)} caminhos` : "Copiar caminho"}
      </button>
    </div>
  {/if}

  {#if dragging}
    <div class="drop">
      <div><Icon name="open-folder" size={28} /><span>Solte a pasta para analisar</span></div>
    </div>
  {/if}

  {#if toast}
    <div class="toast" class:error={toast.kind === "error"}>{toast.text}</div>
  {/if}
</main>

<style>
  main {
    height: 100%;
    position: relative;
  }
  .drag-only {
    position: absolute;
    inset: 0 0 auto 0;
    height: 40px;
  }
  .results {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .top {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    padding: 0 16px 12px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 52px;
    flex: none;
  }
  main.mac .toolbar {
    padding-left: 72px;
  }
  .title {
    min-width: 0;
    max-width: 280px;
    margin-right: 10px;
  }
  .tname {
    font-weight: 650;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tpath {
    color: var(--faint);
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .spacer {
    flex: 1;
    align-self: stretch;
  }
  .sep {
    width: 1px;
    height: 18px;
    background: var(--line-strong);
    margin: 0 4px;
  }
  .summary {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 12px 16px;
    margin-bottom: 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    box-shadow: var(--shadow);
    flex: none;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .big .num {
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .big small {
    color: var(--muted);
    font-size: 12.5px;
  }
  .facts {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    color: var(--muted);
    flex: 1;
    min-width: 0;
  }
  .dot {
    color: var(--faint);
  }
  .warnchip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    margin-left: 6px;
    padding: 0 8px;
    border: 0;
    border-radius: 11px;
    background: color-mix(in srgb, var(--warn) 15%, transparent);
    color: var(--warn);
    font-size: 12px;
    font-weight: 550;
  }
  .disk {
    display: flex;
    flex-direction: column;
    gap: 5px;
    width: 220px;
    flex: none;
  }
  .disklbl {
    color: var(--muted);
    font-size: 12px;
    text-align: right;
  }
  .disklbl b {
    color: var(--text);
    font-weight: 600;
  }
  .content {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }

  .tagpick {
    position: relative;
  }
  .tagpick .btn.active {
    border-color: var(--accent);
    color: var(--accent);
  }
  .fdots {
    display: inline-flex;
  }
  .fdots i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    box-shadow: 0 0 0 1.5px var(--panel);
  }
  .fdots i + i {
    margin-left: -3px;
  }
  .tagmenu {
    position: absolute;
    top: 34px;
    right: 0;
    z-index: 55;
    width: 220px;
    padding: 5px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--panel-2);
    box-shadow: var(--shadow-pop);
  }
  .tagmenu button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-align: left;
  }
  .tagmenu button:hover {
    background: var(--hover);
  }
  .tagmenu button:disabled {
    opacity: 0.35;
    pointer-events: none;
  }
  .tagmenu .check {
    width: 12px;
    color: var(--accent);
    font-weight: 700;
  }
  .tagmenu i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  .tagmenu .tname {
    flex: 1;
  }
  .tagmenu .tcount {
    color: var(--muted);
    font-size: 12px;
  }
  .tagmenu hr {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 4px 2px;
  }

  .menu {
    position: fixed;
    z-index: 50;
    width: 236px;
    padding: 5px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--panel-2);
    box-shadow: var(--shadow-pop);
  }
  .mhead {
    padding: 5px 9px 6px;
    color: var(--muted);
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    height: 28px;
    padding: 0 9px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-align: left;
  }
  .menu button:hover {
    background: var(--accent);
    color: var(--accent-text);
  }

  .drop {
    position: fixed;
    inset: 10px;
    z-index: 60;
    display: grid;
    place-items: center;
    border: 2px dashed var(--accent);
    border-radius: 16px;
    background: color-mix(in srgb, var(--bg) 82%, transparent);
    backdrop-filter: blur(3px);
    pointer-events: none;
  }
  .drop div {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    color: var(--accent);
    font-size: 15px;
    font-weight: 600;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 80px;
    z-index: 70;
    max-width: min(640px, calc(100% - 48px));
    padding: 10px 16px;
    border-radius: 10px;
    background: var(--text);
    color: var(--bg);
    font-weight: 500;
    box-shadow: var(--shadow-pop);
    transform: translateX(-50%);
    animation: pop 0.18s ease-out;
  }
  .toast.error {
    background: var(--danger);
    color: #fff;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translate(-50%, 6px);
    }
  }
</style>
