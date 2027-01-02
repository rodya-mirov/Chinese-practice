<script lang="ts">
  import type { Construction } from "./api";

  // Styled by --pinyin-size, as the readings of a word are.
  let { construction }: { construction: Construction } = $props();
</script>

<p class="pinyin" lang="zh-Latn-pinyin">{construction.pinyin}</p>
<p>{construction.meaning}</p>
<p class="muted">{construction.note}</p>
<p class="example" lang="zh-Hans">{construction.example}</p>
<p class="muted">{construction.translation}</p>

<style>
  p {
    margin: 0;
  }

  .pinyin {
    color: var(--accent);
    font-size: var(--pinyin-size, inherit);
    font-weight: 600;
  }

  .muted {
    color: var(--muted);
  }

  .example {
    margin-top: 0.375rem;
  }
</style>
