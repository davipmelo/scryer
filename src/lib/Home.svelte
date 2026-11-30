<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Volume } from "./api";
  import { bytes, middle } from "./format";
  import Icon from "./Icon.svelte";

  let { onScan, onPick }: { onScan: (path: string) => void; onPick: () => void } = $props();

  let volumes = $state<Volume[]>([]);
  let loaded = $state(false);

  async function load() {
    try {
      volumes = await api.volumes();
    } finally {
      loaded = true;
    }
  }

  onMount(() => {
    load();
    // atualiza quando um disco é conectado ou desconectado
    const t = setInterval(load, 5000);
    return () => clearInterval(t);
  });

  function used(v: Volume) {
    return v.total > 0 ? (v.total - v.free) / v.total : 0;
  }
</script>

<div class="home">
  <div class="drag" data-tauri-drag-region></div>
  <div class="inner">
    <header>
      <img src="/logo.svg" alt="" width="56" height="56" />
      <div>
        <h1>Scryer</h1>
        <p>Escolha um disco ou uma pasta para ver o que está ocupando espaço.</p>
      </div>
    </header>

    <div class="list">
      {#each volumes as v (v.path)}
        <button class="vol" onclick={() => onScan(v.path)} title={v.path}>
          <span class="vicon" class:home={v.kind === "home"}>
            <Icon name={v.kind === "home" ? "home" : v.removable ? "external" : "disk"} size={20} />
          </span>
          <span class="vmain">
            <span class="vtop">
              <span class="vname">{v.name}</span>
              <span class="vpath">{middle(v.path, 48)}</span>
            </span>
            {#if v.total > 0}
              <span class="bar"><i style:width="{used(v) * 100}%"></i></span>
              <span class="vspace num">
                <b>{bytes(v.free)}</b> livres de {bytes(v.total)}
              </span>
            {/if}
          </span>
          <span class="go"><Icon name="chevron" /></span>
        </button>
      {:else}
        {#if loaded}
          <div class="none">Nenhum disco encontrado.</div>
        {/if}
      {/each}
    </div>

    <div class="pick">
      <button class="btn primary" onclick={onPick}>
        <Icon name="open-folder" /> Escolher pasta…
      </button>
      <span>ou arraste uma pasta para esta janela</span>
    </div>
  </div>
</div>

<style>
  .home {
    height: 100%;
    overflow-y: auto;
    position: relative;
  }
  .drag {
    position: absolute;
    inset: 0 0 auto 0;
    height: 40px;
  }
  .inner {
    max-width: 620px;
    margin: 0 auto;
    padding: 72px 24px 48px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 28px;
  }
  h1 {
    margin: 0 0 2px;
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  header p {
    margin: 0;
    color: var(--muted);
    font-size: 14px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    padding: 14px 16px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    box-shadow: var(--shadow);
    text-align: left;
    transition: border-color 0.12s, transform 0.12s;
  }
  .vol:hover {
    border-color: var(--accent);
  }
  .vol:hover .go {
    color: var(--accent);
    transform: translateX(2px);
  }
  .vicon {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--accent);
    flex: none;
  }
  .vicon.home {
    color: var(--accent-2);
    background: color-mix(in srgb, var(--accent-2) 14%, transparent);
  }
  .vmain {
    display: flex;
    flex-direction: column;
    gap: 7px;
    flex: 1;
    min-width: 0;
  }
  .vtop {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }
  .vname {
    font-weight: 600;
    font-size: 14px;
    white-space: nowrap;
  }
  .vpath {
    color: var(--faint);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .vspace {
    color: var(--muted);
    font-size: 12px;
  }
  .vspace b {
    color: var(--text);
    font-weight: 600;
  }
  .go {
    color: var(--faint);
    transition: transform 0.12s, color 0.12s;
  }
  .none {
    color: var(--muted);
    padding: 12px 4px;
  }
  .pick {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 20px;
    color: var(--muted);
  }
  .pick .btn {
    height: 32px;
    padding: 0 14px;
  }
</style>
