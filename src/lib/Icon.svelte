<script lang="ts">
  // Ícones desenhados à mão (traço de 1.6 px, 20×20), para não depender de nada externo.
  let { name, size = 16 }: { name: string; size?: number } = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 20 20"
  fill="none"
  stroke="currentColor"
  stroke-width="1.6"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === "folder"}
    <path d="M2 5a1.5 1.5 0 0 1 1.5-1.5h4.2l1.8 2h7a1.5 1.5 0 0 1 1.5 1.5v8.5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 2 15.5z" fill="currentColor" fill-opacity="0.62" stroke="none" />
    <path d="M2 8.2a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v7.3a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 2 15.5z" fill="currentColor" stroke="none" />
  {:else if name === "file"}
    <path d="M5 2.5h6.5l3.5 3.5v10a1.5 1.5 0 0 1-1.5 1.5h-8.5A1.5 1.5 0 0 1 3.5 16V4A1.5 1.5 0 0 1 5 2.5z" />
    <path d="M11.5 2.5V6h3.5" />
  {:else if name === "chevron"}
    <path d="M7.5 5l5 5-5 5" />
  {:else if name === "disk"}
    <rect x="2.5" y="5" width="15" height="10" rx="2" />
    <path d="M5.5 11.5h4" />
    <circle cx="14" cy="11.5" r="0.6" fill="currentColor" />
  {:else if name === "external"}
    <rect x="5" y="2.5" width="10" height="15" rx="2" />
    <path d="M8 14.5h4" />
  {:else if name === "home"}
    <path d="M3 9l7-6 7 6v7.5a1 1 0 0 1-1 1h-4v-5H8v5H4a1 1 0 0 1-1-1z" />
  {:else if name === "open-folder"}
    <path d="M2.5 15.5V5a1.5 1.5 0 0 1 1.5-1.5h3.5l1.8 2h5.7A1.5 1.5 0 0 1 16.5 7v1.5" />
    <path d="M2.5 15.5l2.4-6a1.5 1.5 0 0 1 1.4-1h11a1 1 0 0 1 .9 1.4l-2.2 5.1a1.5 1.5 0 0 1-1.4 1z" />
  {:else if name === "back"}
    <path d="M12 4.5L6.5 10l5.5 5.5" />
  {:else if name === "refresh"}
    <path d="M16 10a6 6 0 1 1-1.8-4.3" />
    <path d="M16 3.5v3.5h-3.5" />
  {:else if name === "reveal"}
    <path d="M11 3.5h5.5V9" />
    <path d="M16.5 3.5L9.5 10.5" />
    <path d="M14 12v3a1.5 1.5 0 0 1-1.5 1.5h-7.5A1.5 1.5 0 0 1 3.5 15V7.5A1.5 1.5 0 0 1 5 6h3" />
  {:else if name === "copy"}
    <rect x="7" y="7" width="10" height="10" rx="1.5" />
    <path d="M13 7V4.5A1.5 1.5 0 0 0 11.5 3h-7A1.5 1.5 0 0 0 3 4.5v7A1.5 1.5 0 0 0 4.5 13H7" />
  {:else if name === "tree"}
    <path d="M4 4h5M7 8h6M7 12h6M10 16h6M5 4v8h2M8 12v4h2" />
  {:else if name === "list"}
    <path d="M7.5 5h9M7.5 10h9M7.5 15h9" />
    <circle cx="4" cy="5" r="0.8" fill="currentColor" />
    <circle cx="4" cy="10" r="0.8" fill="currentColor" />
    <circle cx="4" cy="15" r="0.8" fill="currentColor" />
  {:else if name === "types"}
    <rect x="3" y="3" width="6" height="6" rx="1.2" />
    <rect x="11" y="3" width="6" height="6" rx="1.2" />
    <rect x="3" y="11" width="6" height="6" rx="1.2" />
    <rect x="11" y="11" width="6" height="6" rx="1.2" />
  {:else if name === "stats"}
    <path d="M3.5 16.5h13" />
    <rect x="4.5" y="10" width="2.6" height="6.5" rx="0.8" />
    <rect x="8.7" y="5" width="2.6" height="11.5" rx="0.8" />
    <rect x="12.9" y="8" width="2.6" height="8.5" rx="0.8" />
  {:else if name === "tag"}
    <path d="M3 4.5A1.5 1.5 0 0 1 4.5 3h5l7.5 7.5-6.5 6.5L3 9.5z" />
    <circle cx="7" cy="7" r="1.2" fill="currentColor" />
  {:else if name === "warning"}
    <path d="M10 3l7.5 13.5h-15z" />
    <path d="M10 8.5v3.5" />
    <circle cx="10" cy="14.2" r="0.5" fill="currentColor" />
  {:else if name === "open"}
    <path d="M6 14l8-8M8 6h6v6" />
  {:else if name === "close"}
    <path d="M5.5 5.5l9 9M14.5 5.5l-9 9" />
  {:else if name === "locate"}
    <circle cx="10" cy="10" r="5.5" />
    <circle cx="10" cy="10" r="1.6" fill="currentColor" />
    <path d="M10 1.5v3M10 15.5v3M1.5 10h3M15.5 10h3" />
  {/if}
</svg>

<style>
  .icon {
    flex: none;
    display: block;
  }
</style>
