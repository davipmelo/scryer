<script lang="ts">
  // Bolinhas das tags do Finder, sobrepostas como no Finder.
  import type { Tag } from "./api";
  import { tagDots } from "./format";

  let { tags }: { tags: Tag[] } = $props();
  const dots = $derived(tagDots(tags));
  const names = $derived(tags.map((t) => t.name).join(", "));
</script>

{#if dots.length}
  <span class="dots" title={names}>
    {#each dots as c, i (i)}
      <i style:background={c} style:z-index={dots.length - i}></i>
    {/each}
  </span>
{/if}

<style>
  .dots {
    display: inline-flex;
    align-items: center;
    flex: none;
  }
  .dots i {
    position: relative;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    box-shadow: 0 0 0 1.5px var(--panel);
  }
  .dots i + i {
    margin-left: -3px;
  }
</style>
