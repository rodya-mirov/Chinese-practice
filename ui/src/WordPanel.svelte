<script lang="ts">
  import { lookUp, type Entry } from "./api";

  interface Props {
    /** Whether words can be looked up yet. */
    ready: boolean;
    /** Why they can't be, if getting ready failed. */
    error: string;
    word: string | undefined;
    onretry: () => void;
  }

  let { ready, error, word, onretry }: Props = $props();
</script>

{#snippet readings(entries: Entry[])}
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
{/snippet}

<aside aria-label="Word">
  {#if error}
    <div class="error" role="alert">
      <p>{error}</p>
      <button onclick={onretry}>Try again</button>
    </div>
  {:else if !ready}
    <p class="hint" role="status">
      Getting the dictionary ready… The first time, this includes a download.
    </p>
  {:else if !word}
    <div class="hint">
      <p>Click an underlined word to see its pinyin and meaning.</p>
      <p>A solid line means that the word is in your vocabulary, and a dotted one that it isn’t.</p>
    </div>
  {:else}
    <!-- Drawn anew for each word, so that it starts at the top. -->
    {#key word}
      <div class="word" aria-live="polite">
        <h2 lang="zh-Hans">{word}</h2>
        {#await lookUp(word) then { entries, characters, saved }}
          {#if saved !== null}
            <p class="saved">{saved ? "In your vocabulary" : "Not in your vocabulary"}</p>
          {/if}
          {#if entries.length > 0}
            {@render readings(entries)}
          {:else}
            <p class="hint">The dictionary only has this word’s characters.</p>
          {/if}
          {#if characters.length > 0}
            <section>
              <h3>Characters</h3>
              {#each characters as { character, entries } (character)}
                <h4 lang="zh-Hans">{character}</h4>
                {@render readings(entries)}
              {/each}
            </section>
          {/if}
        {:catch failure}
          <p class="error" role="alert">Couldn’t look the word up: {failure}</p>
        {/await}
      </div>
    {/key}
  {/if}
</aside>

<style>
  aside {
    min-width: 0;
    min-height: 0;
    background: var(--surface);
    overflow-wrap: anywhere;
  }

  .word {
    height: 100%;
    overflow-y: auto;
  }

  .word,
  .hint,
  div.error {
    padding: 1rem 1.25rem;
  }

  .word .hint {
    padding: 0;
  }

  p {
    margin: 0;
  }

  h2 {
    margin: 0;
    font-size: 2rem;
    font-weight: 600;
    line-height: 1.3;
  }

  .hint {
    color: var(--muted);
  }

  .hint p + p {
    margin-top: 0.75rem;
  }

  .saved {
    color: var(--muted);
    font-size: 0.875rem;
  }

  .error {
    color: var(--error);
  }

  .error p {
    margin-bottom: 0.5rem;
  }

  .reading {
    margin-top: 0.5rem;
  }

  .pinyin {
    color: var(--accent);
    font-size: 1.2rem;
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding-left: 1.1rem;
  }

  section {
    margin-top: 1.25rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--line);
    font-size: 0.875rem;
  }

  h3 {
    margin: 0;
    color: var(--muted);
    font-size: inherit;
    font-weight: 400;
  }

  h4 {
    margin: 0.75rem 0 0;
    font-size: 1.25rem;
    font-weight: 600;
    line-height: 1.3;
  }

  section .reading {
    margin-top: 0.125rem;
  }

  section .pinyin {
    font-size: 1rem;
  }
</style>
