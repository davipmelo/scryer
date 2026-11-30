<script lang="ts">
  import { onMount } from "svelte";
  import { open, ask, message } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, type Progress, type Summary } from "./lib/api";
  import { bytes, count, duration, fileManager, isMac, middle, plural } from "./lib/format";
  import Icon from "./lib/Icon.svelte";
  import Home from "./lib/Home.svelte";
  import Scanning from "./lib/Scanning.svelte";
  import TreeView from "./lib/TreeView.svelte";
  import FilesView from "./lib/FilesView.svelte";
  import TypesView from "./lib/TypesView.svelte";

  type Screen = "home" | "scanning" | "results";
  type Tab = "tree" | "files" | "types";
  /** O que as ações (Finder, Lixeira, menu) precisam saber de um item. */
  type Item = { id: number; name: string; isDir: boolean; alloc: number };

  let screen = $state<Screen>("home");
  let tab = $state<Tab>("tree");
  let summary = $state<Summary | null>(null);
  let progress = $state<Progress | null>(null);
  let rev = $state(0);
  let focus = $state<{ id: number; n: number } | null>(null);
  let extFilter = $state<string | null>(null);
  let selected = $state<Item | null>(null);
  let menu = $state<{ x: number; y: number; item: Item; fromList: boolean } | null>(null);
  let toast = $state<{ text: string; kind: "ok" | "error" } | null>(null);
  let dragging = $state(false);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let poll: ReturnType<typeof setInterval> | undefined;

  function showToast(text: string, kind: "ok" | "error" = "ok") {
    toast = { text, kind };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), kind === "error" ? 7000 : 5000);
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
      tab = "tree";
      extFilter = null;
      selected = null;
      rev = 0;
      screen = "results";
    }
  }

  async function pickFolder() {
    const dir = await open({ directory: true, multiple: false, title: "Escolha a pasta para analisar" });
    if (typeof dir === "string") scan(dir);
  }

  // ---------- ações ----------

  async function revealItem(it: Item) {
    try {
      await api.reveal(it.id);
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function openItem(it: Item) {
    try {
      await api.openItem(it.id);
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  async function copyPath(it: Item) {
    const p = await api.nodePath(it.id);
    await navigator.clipboard.writeText(p);
    showToast("Caminho copiado");
  }

  function showInTree(it: Item) {
    tab = "tree";
    focus = { id: it.id, n: (focus?.n ?? 0) + 1 };
  }

  async function trashItem(it: Item) {
    if (it.id === 0) return;
    const what = it.isDir ? "a pasta" : "o arquivo";
    const ok = await ask(`Mover ${what} “${it.name}” (${bytes(it.alloc)}) para a Lixeira?`, {
      title: "Mover para a Lixeira",
      kind: "warning",
      okLabel: "Mover para a Lixeira",
      cancelLabel: "Cancelar",
    });
    if (!ok) return;
    try {
      const r = await api.trash([it.id]);
      if (r.failed.length) {
        await message(r.failed.join("\n"), { title: "Não foi possível mover para a Lixeira", kind: "error" });
        return;
      }
      summary = await api.summary();
      rev++;
      showToast(`“${it.name}” foi para a Lixeira (${bytes(it.alloc)}). Esvazie a Lixeira para liberar o espaço.`);
    } catch (e) {
      showToast(String(e), "error");
    }
  }

  function openMenu(e: MouseEvent, item: Item, fromList: boolean) {
    const w = 236;
    const h = fromList ? 196 : 164;
    menu = {
      x: Math.min(e.clientX, window.innerWidth - w - 8),
      y: Math.min(e.clientY, window.innerHeight - h - 8),
      item,
      fromList,
    };
  }

  function menuDo(fn: (it: Item) => void) {
    const it = menu!.item;
    menu = null;
    fn(it);
  }

  function errorsHelp() {
    const extra = isMac
      ? "\n\nPara o Scryer conseguir ler tudo, abra Ajustes do Sistema → Privacidade e Segurança → Acesso Total ao Disco e ative o Scryer."
      : "\n\nPara ler pastas do sistema, abra o Scryer como administrador.";
    message(
      `${plural(summary?.errors ?? 0, "item não pôde ser lido", "itens não puderam ser lidos")} por falta de permissão. O tamanho deles não entra nas somas.${extra}`,
      { title: "Itens sem acesso", kind: "info" },
    );
  }

  const used = $derived(summary && summary.disk_total ? (summary.disk_total - summary.disk_free) / summary.disk_total : 0);

  onMount(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type === "over" || e.payload.type === "enter") dragging = screen !== "scanning";
        else if (e.payload.type === "leave") dragging = false;
        else if (e.payload.type === "drop") {
          dragging = false;
          if (screen !== "scanning" && e.payload.paths.length) scan(e.payload.paths[0]);
        }
      })
      .then((u) => (unlisten = u));

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") menu = null;
      const mod = isMac ? e.metaKey : e.ctrlKey;
      if (mod && e.key.toLowerCase() === "o") {
        e.preventDefault();
        if (screen !== "scanning") pickFolder();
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

<svelte:window onclick={() => (menu = null)} onblur={() => (menu = null)} />

<main class:mac={isMac}>
  {#if screen === "home"}
    <Home onScan={scan} onPick={pickFolder} />
  {:else if screen === "scanning"}
    <Scanning {progress} onCancel={() => api.cancelScan()} />
  {:else if summary}
    <div class="results">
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
        </div>

        <div class="spacer" data-tauri-drag-region></div>
        <button
          class="btn ghost icon-only"
          title={`Mostrar no ${fileManager}`}
          disabled={!selected}
          onclick={() => selected && revealItem(selected)}
        >
          <Icon name="reveal" />
        </button>
        <button
          class="btn ghost icon-only danger"
          title="Mover para a Lixeira"
          disabled={!selected || selected.id === 0}
          onclick={() => selected && trashItem(selected)}
        >
          <Icon name="trash" />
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
            {rev}
            {focus}
            onMenu={(e, r) => openMenu(e, { id: r.id, name: r.name, isDir: r.is_dir, alloc: r.alloc }, false)}
            onTrash={(r) => trashItem({ id: r.id, name: r.name, isDir: r.is_dir, alloc: r.alloc })}
            onReveal={(r) => revealItem({ id: r.id, name: r.name, isDir: r.is_dir, alloc: r.alloc })}
            onSelect={(r) => (selected = r ? { id: r.id, name: r.name, isDir: r.is_dir, alloc: r.alloc } : null)}
          />
        {:else if tab === "files"}
          <FilesView
            {rev}
            ext={extFilter}
            onClearExt={() => (extFilter = null)}
            onMenu={(e, f) => openMenu(e, { id: f.id, name: f.name, isDir: false, alloc: f.alloc }, true)}
            onTrash={(f) => trashItem({ id: f.id, name: f.name, isDir: false, alloc: f.alloc })}
            onReveal={(f) => revealItem({ id: f.id, name: f.name, isDir: false, alloc: f.alloc })}
            onSelect={(f) => (selected = f ? { id: f.id, name: f.name, isDir: false, alloc: f.alloc } : null)}
          />
        {:else}
          <TypesView
            {rev}
            onPick={(ext) => {
              extFilter = ext;
              tab = "files";
            }}
          />
        {/if}
      </div>
    </div>
  {/if}

  {#if menu}
    <div class="menu" style:left="{menu.x}px" style:top="{menu.y}px" role="menu">
      <div class="mhead">{menu.item.name}</div>
      <button role="menuitem" onclick={() => menuDo(revealItem)}><Icon name="reveal" size={15} /> Mostrar no {fileManager}</button>
      <button role="menuitem" onclick={() => menuDo(openItem)}><Icon name="open" size={15} /> Abrir</button>
      {#if menu.fromList}
        <button role="menuitem" onclick={() => menuDo(showInTree)}><Icon name="locate" size={15} /> Mostrar na árvore</button>
      {/if}
      <button role="menuitem" onclick={() => menuDo(copyPath)}><Icon name="copy" size={15} /> Copiar caminho</button>
      <hr />
      <button role="menuitem" class="danger" disabled={menu.item.id === 0} onclick={() => menuDo(trashItem)}>
        <Icon name="trash" size={15} /> Mover para a Lixeira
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
  .results {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 0 16px 16px;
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

  .menu {
    position: fixed;
    z-index: 50;
    width: 236px;
    padding: 5px;
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    background: var(--panel);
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
    color: #fff;
  }
  .menu button.danger {
    color: var(--danger);
  }
  .menu button.danger:hover {
    background: var(--danger);
    color: #fff;
  }
  .menu button:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .menu hr {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 4px 2px;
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
    bottom: 26px;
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
