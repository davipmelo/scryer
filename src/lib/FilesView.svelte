<script lang="ts">
  import { api, type FileRow } from "./api";
  import { bytes, date, dateLong, isMac } from "./format";
  import Icon from "./Icon.svelte";

  let {
    rev,
    ext,
    onClearExt,
    onMenu,
    onTrash,
    onReveal,
    onSelect,
  }: {
    rev: number;
    ext: string | null;
    onClearExt: () => void;
    onMenu: (e: MouseEvent, f: FileRow) => void;
    onTrash: (f: FileRow) => void;
    onReveal: (f: FileRow) => void;
    onSelect: (f: FileRow | null) => void;
  } = $props();

  const LIMIT = 1000;
  let files = $state<FileRow[]>([]);
  let loaded = $state(false);
  let sel = $state(-1);
  let body = $state<HTMLDivElement>();

  $effect(() => {
    rev;
    const e = ext;
    api.largestFiles(LIMIT, e).then((r) => {
      files = r;
      loaded = true;
      sel = Math.min(sel, r.length - 1);
      if (sel < 0 && r.length) sel = 0;
      onSelect(files[sel] ?? null);
    });
  });

  function pick(i: number) {
    sel = i;
    onSelect(files[i] ?? null);
    const el = body?.querySelectorAll(".tr")[i] as HTMLElement | undefined;
    el?.scrollIntoView({ block: "nearest" });
  }

  function onKey(e: KeyboardEvent) {
    const f = files[sel];
    if (e.key === "ArrowDown") {
      e.preventDefault();
      pick(Math.min(files.length - 1, sel + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      pick(Math.max(0, sel - 1));
    } else if (e.key === "Enter" && f) {
      onReveal(f);
    } else if (f && (e.key === "Delete" || (isMac && e.metaKey && e.key === "Backspace"))) {
      e.preventDefault();
      onTrash(f);
    }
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
      <span class="hint">Os {LIMIT.toLocaleString("pt-BR")} maiores arquivos de toda a pasta varrida</span>
    {/if}
  </div>

  <div class="table">
    <div class="thead cols">
      <div class="h">Nome</div>
      <div class="h">Pasta</div>
      <div class="h right">Tamanho</div>
      <div class="h right">Modificado</div>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="tbody" bind:this={body} tabindex="0" role="listbox" onkeydown={onKey}>
      {#each files as f, i (f.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="tr cols"
          class:sel={i === sel}
          role="option"
          aria-selected={i === sel}
          tabindex="-1"
          title={`${f.folder}\nOcupa no disco: ${bytes(f.alloc)}\nModificado: ${dateLong(f.mtime)}`}
          onclick={() => pick(i)}
          ondblclick={() => onReveal(f)}
          oncontextmenu={(e) => {
            e.preventDefault();
            pick(i);
            onMenu(e, f);
          }}
        >
          <div class="name"><span class="ficon"><Icon name="file" /></span><span class="label">{f.name}</span></div>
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
  .cols {
    grid-template-columns: minmax(200px, 1.1fr) minmax(160px, 1.4fr) 96px 100px;
  }
  .h {
    padding: 0 6px;
  }
  .h.right {
    text-align: right;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ficon {
    color: var(--faint);
  }
  .label {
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
