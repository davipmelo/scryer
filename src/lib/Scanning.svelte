<script lang="ts">
  import type { Progress } from "./api";
  import { baseName, bytes, count, duration, middle } from "./format";

  let { progress, onCancel }: { progress: Progress | null; onCancel: () => void } = $props();
</script>

<div class="scan">
  <div class="drag" data-tauri-drag-region></div>
  <div class="card">
    <div class="label">Varrendo</div>
    <div class="name" title={progress?.path}>{progress ? baseName(progress.path) : ""}</div>

    <div class="indeterminate"><i></i></div>

    <div class="stats num">
      <div>
        <b>{bytes(progress?.bytes ?? 0)}</b>
        <span>encontrados</span>
      </div>
      <div>
        <b>{count(progress?.files ?? 0)}</b>
        <span>arquivos</span>
      </div>
      <div>
        <b>{count(progress?.dirs ?? 0)}</b>
        <span>pastas</span>
      </div>
      <div>
        <b>{duration(progress?.elapsed_ms ?? 0)}</b>
        <span>tempo</span>
      </div>
    </div>

    <div class="current" title={progress?.current}>{middle(progress?.current ?? "", 80)}</div>

    <button class="btn" onclick={onCancel}>Cancelar</button>
  </div>
</div>

<style>
  .scan {
    height: 100%;
    display: grid;
    place-items: center;
    position: relative;
  }
  .drag {
    position: absolute;
    inset: 0 0 auto 0;
    height: 40px;
  }
  .card {
    width: min(560px, calc(100% - 48px));
    padding: 28px 28px 24px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--panel);
    box-shadow: var(--shadow);
    text-align: center;
  }
  .label {
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .name {
    margin: 4px 0 18px;
    font-size: 20px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .indeterminate {
    position: relative;
    height: 4px;
    border-radius: 2px;
    background: var(--bar-track);
    overflow: hidden;
  }
  .indeterminate i {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 35%;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    animation: slide 1.3s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      left: -35%;
    }
    to {
      left: 100%;
    }
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    margin: 22px 0 16px;
  }
  .stats div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .stats b {
    font-size: 17px;
    font-weight: 650;
  }
  .stats span {
    color: var(--muted);
    font-size: 12px;
  }
  .current {
    height: 18px;
    margin-bottom: 20px;
    color: var(--faint);
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
