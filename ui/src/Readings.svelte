<script lang="ts">
  import type { Entry } from "./api";

  // Styled by --reading-gap and --pinyin-size where the usual ones don't fit.
  let { entries }: { entries: Entry[] } = $props();
</script>

{#each entries as entry}
  <div class="reading">
    <p class="pinyin" lang="zh-Latn-pinyin">{entry.pinyin}</p>
    <ul>
      {#each entry.definitions as definition}
        <li>{definition}</li>
      {/each}
    </ul>
  </div>
{/each}

<style>
  .reading {
    margin-top: var(--reading-gap, 0.5rem);
  }

  .pinyin {
    margin: 0;
    color: var(--accent);
    font-size: var(--pinyin-size, 1.2rem);
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding-left: 1.1rem;
    /* Also inside another list. */
    list-style: disc;
  }
</style>
