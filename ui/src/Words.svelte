<script lang="ts">
  import {
    getLookups,
    getOutlook,
    ignoreWords,
    lookUp,
    searchWords,
    type Entry,
    type SavedWord,
  } from "./api";
  import Listing from "./Listing.svelte";
  import Readings from "./Readings.svelte";

  let { active = true }: { active?: boolean } = $props();

  /** What the vocabulary itself has, for when the dictionary isn't there. */
  const own = ({ traditional, pinyin, meaning }: SavedWord): Entry[] => [
    { traditional, pinyin, definitions: meaning.split("; ").filter(Boolean) },
  ];

  const time = (at: string) =>
    new Date(at).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" });
</script>

<Listing
  noun="word"
  {active}
  selectable
  key={(word: SavedWord) => word.simplified}
  title={(word) => word.simplified}
  search={searchWords}
  outlook={getOutlook}
  ignore={ignoreWords}
  hint="Click a word to see its meanings, and when it was looked up."
>
  {#snippet about(word)}
    {#if word.traditional && word.traditional !== word.simplified}
      <p class="muted">Traditional: <span lang="zh-Hant">{word.traditional}</span></p>
    {/if}
    {#await lookUp(word.simplified)}
      <Readings entries={own(word)} />
    {:then { entries }}
      <Readings {entries} />
    {:catch}
      <Readings entries={own(word)} />
    {/await}
  {/snippet}

  {#snippet more(word)}
    <section>
      <h3>Looked up</h3>
      {#await getLookups(word.simplified) then lookups}
        {#if lookups.length === 0}
          <p>Never</p>
        {:else}
          <ul aria-label="Looked up">
            {#each lookups as at}<li>{time(at)}</li>{/each}
          </ul>
        {/if}
      {:catch failure}
        <p class="error" role="alert">Couldn’t read when: {failure}</p>
      {/await}
    </section>
  {/snippet}
</Listing>

<style>
  p {
    margin: 0.25rem 0;
  }

  .muted {
    color: var(--muted);
  }

  .error {
    color: var(--error);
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

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 0.125rem 0;
  }
</style>
