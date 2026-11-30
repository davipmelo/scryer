<script lang="ts">
  // Pede o Acesso Total ao Disco uma vez (macOS). Some sozinha quando o acesso é liberado.
  import { onMount } from "svelte";
  import { api } from "./api";
  import Icon from "./Icon.svelte";

  let { onGranted, onSkip }: { onGranted: () => void; onSkip: () => void } = $props();

  let opened = $state(false);

  async function openSettings() {
    await api.openFullDiskAccessSettings();
    opened = true;
  }

  onMount(() => {
    const t = setInterval(async () => {
      if (await api.fullDiskAccess()) {
        clearInterval(t);
        onGranted();
      }
    }, 1500);
    return () => clearInterval(t);
  });
</script>

<div class="access">
  <div class="drag" data-tauri-drag-region></div>
  <div class="card">
    <img src="/logo.svg" alt="" width="56" height="56" />
    <h1>Permitir acesso a todos os arquivos</h1>
    <p>
      Para ler qualquer pasta sem ficar pedindo permissão, o Scryer precisa do <b>Acesso Total ao Disco</b>.
      Você libera uma vez e não precisa mais.
    </p>
    <p class="safe">O Scryer só lê tamanhos, datas e tags. Ele nunca altera, cria ou apaga nada.</p>

    <ol>
      <li>Clique em <b>Abrir Ajustes</b>.</li>
      <li>Ative o <b>Scryer</b> na lista. Se ele não aparecer, clique em <b>+</b> e escolha o Scryer na pasta Aplicativos.</li>
      <li>Se o macOS pedir, clique em <b>Sair e Reabrir</b>.</li>
    </ol>

    <div class="actions">
      <button class="btn primary" onclick={openSettings}><Icon name="reveal" size={14} /> Abrir Ajustes</button>
      <button class="btn ghost" onclick={onSkip}>Agora não</button>
    </div>
    {#if opened}
      <div class="wait"><span class="spin"></span> Esperando o acesso ser liberado…</div>
    {/if}
  </div>
</div>

<style>
  .access {
    height: 100%;
    display: grid;
    place-items: center;
    position: relative;
    overflow-y: auto;
  }
  .drag {
    position: absolute;
    inset: 0 0 auto 0;
    height: 40px;
  }
  .card {
    width: min(540px, calc(100% - 48px));
    padding: 32px 32px 26px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--panel);
    box-shadow: var(--shadow);
  }
  h1 {
    margin: 16px 0 8px;
    font-size: 20px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  p {
    margin: 0 0 10px;
    color: var(--muted);
    font-size: 13.5px;
    line-height: 1.5;
  }
  p b,
  ol b {
    color: var(--text);
  }
  .safe {
    color: var(--accent);
  }
  ol {
    margin: 16px 0 22px;
    padding-left: 20px;
    color: var(--muted);
    line-height: 1.7;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .actions .btn {
    height: 32px;
    padding: 0 14px;
  }
  .wait {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 14px;
    color: var(--muted);
    font-size: 12.5px;
  }
  .spin {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid var(--bar-track);
    border-top-color: var(--accent);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
