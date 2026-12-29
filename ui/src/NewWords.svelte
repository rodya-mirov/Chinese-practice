<script lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  import type { OtherWord } from "./api";
  import Readings from "./Readings.svelte";

  let { words, add: save }: { words: OtherWord[]; add: (word: string) => Promise<unknown> } =
    $props();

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
      await save(word);
      chosen.set(word, "added");
    } catch (error) {
      chosen.set(word, { error: String(error) });
    }
  }
</script>

<section aria-labelledby="new-words">
  <h2 id="new-words">Not in your vocabulary</h2>
  <p class="muted">Add the ones you want to learn, and practise them with the rest of the story.</p>
  <ul>
    {#each words as { simplified, entries } (simplified)}
      <li>
        <span class="word" lang="zh-Hans">{simplified}</span>
        <div class="readings"><Readings {entries} /></div>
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
    align-items: start;
    column-gap: 1rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--line);
  }

  .word {
    min-width: 6rem;
    font-size: 1.5rem;
  }

  .readings {
    min-width: 0;
    font-size: 0.9375rem;
    overflow-wrap: anywhere;
    --reading-gap: 0.25rem;
    --pinyin-size: 1.125rem;
  }

  button {
    margin-top: 0.25rem;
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
