<script lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  import { addWord, type OtherWord } from "./api";

  let { words }: { words: OtherWord[] } = $props();

  /** The words that were chosen, and whether each has been added yet or why it couldn't be. */
  const chosen = new SvelteMap<string, "adding" | "added" | { error: string }>();

  const isAdded = (word: string) => chosen.get(word) === "added";

  function failure(word: string) {
    const state = chosen.get(word);
    return typeof state === "object" ? state.error : "";
  }

  async function add(word: string) {
    const now = chosen.get(word);
    if (now === "adding" || now === "added") return;
    chosen.set(word, "adding");
    try {
      await addWord(word);
      chosen.set(word, "added");
    } catch (error) {
      chosen.set(word, { error: String(error) });
    }
  }
</script>

<section aria-labelledby="new-words">
  <h2 id="new-words">Not in your vocabulary</h2>
  <p class="muted">Add the ones you want to learn. The rest are skipped.</p>
  <ul>
    {#each words as { simplified, pinyin, meaning } (simplified)}
      <li>
        <span class="word" lang="zh-Hans">{simplified}</span>
        <span class="pinyin" lang="zh-Latn-pinyin">{pinyin}</span>
        <span class="meaning" title={meaning}>{meaning}</span>
        <!-- Not disabled, so that the keyboard keeps its place in the list. -->
        <button
          class={{ added: isAdded(simplified) }}
          aria-label="{isAdded(simplified) ? 'Added' : 'Add'} {simplified}"
          aria-disabled={isAdded(simplified) || chosen.get(simplified) === "adding"}
          onclick={() => add(simplified)}>{isAdded(simplified) ? "Added" : "Add"}</button>
        {#if failure(simplified)}
          <p class="error" role="alert">Couldn’t add it: {failure(simplified)}</p>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    width: 100%;
  }

  h2 {
    margin: 0;
    font-size: 1.125rem;
    font-weight: 600;
  }

  p {
    margin: 0;
  }

  .muted {
    color: var(--muted);
  }

  ul {
    margin: 0.75rem 0 0;
    padding: 0;
    border-top: 1px solid var(--line);
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: minmax(4rem, auto) minmax(0, 1fr) 5.5rem;
    align-items: center;
    column-gap: 1rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--line);
  }

  .word {
    grid-row: 1 / 3;
    min-width: 6rem;
    font-size: 1.5rem;
  }

  .pinyin {
    grid-area: 1 / 2;
    color: var(--accent);
    font-weight: 600;
  }

  /* Some have dozens of meanings. */
  .meaning {
    display: -webkit-box;
    grid-area: 2 / 2;
    overflow: hidden;
    font-size: 0.9375rem;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  button {
    grid-area: 1 / 3 / 3 / 4;
    padding: 0.375rem 0.5rem;
  }

  .added {
    border-color: transparent;
    background: transparent;
    color: var(--muted);
    cursor: default;
  }

  .error {
    grid-column: 1 / -1;
    color: var(--error);
  }
</style>
