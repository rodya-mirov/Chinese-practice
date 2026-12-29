<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    addWordList,
    getWordLists,
    openLink,
    previewWordList,
    type Edition,
    type ListPreview,
  } from "./api";

  let { onback }: { onback: () => void } = $props();

  let editions = $state.raw<Edition[]>([]);
  let edition = $state.raw<Edition>();
  let level = $state<number>();
  let preview = $state.raw<ListPreview>();
  let asking = $state(false);
  let adding = $state(false);
  let error = $state("");
  let done = $state("");
  let question = $state<HTMLElement>();
  let latest = 0;

  const after = $derived(preview ? preview.vocabulary + preview.new.length : 0);

  async function load() {
    const request = ++latest;
    preview = undefined;
    asking = false;
    error = "";
    if (!edition || !level) return;
    try {
      const answer = await previewWordList(edition.id, level);
      if (request === latest) preview = answer;
    } catch (e) {
      if (request === latest) error = String(e);
    }
  }

  function choose(change: { edition?: Edition; level?: number }) {
    edition = change.edition ?? edition;
    level = change.level ?? level;
    done = "";
    load();
  }

  async function ask() {
    asking = true;
    await tick();
    question?.focus();
  }

  async function add() {
    if (adding || !edition || !level) return;
    adding = true;
    try {
      const added = await addWordList(edition.id, level);
      done = `Added ${count(added)}. To take it back, go to “Backups” in the settings.`;
      await load();
    } catch (e) {
      error = String(e);
      asking = false;
    }
    adding = false;
  }

  async function open(url: string) {
    try {
      await openLink(url);
    } catch (e) {
      error = String(e);
    }
  }

  const number = (n: number) => n.toLocaleString("en-US");
  const count = (n: number) => `${number(n)} ${n === 1 ? "word" : "words"}`;

  /** What a level has beyond the ones below it. */
  function contents({ name, sizes }: Edition, level: number) {
    if (level === 1) return "";
    const below = ["level 1", "levels 1 and 2"][level - 2] ?? `levels 1 to ${level - 1}`;
    const more = sizes[level - 1] - sizes[level - 2];
    return `It has all of ${name} ${below}, and ${number(more)} more.`;
  }

  onMount(async () => {
    try {
      editions = await getWordLists();
    } catch (e) {
      error = String(e);
    }
  });
</script>

{#snippet link(text: string, url: string)}
  <button class="link" role="link" title={url} onclick={() => open(url)}>{text}</button>
{/snippet}

<main>
  <header>
    <button onclick={onback}>← Back</button>
  </header>

  <div class="column">
    <h1>Add a word list</h1>
    <p class="muted">
      Adds the words for a level of the HSK, the standard test of Chinese, to your vocabulary. You see
      what would be added first.
    </p>

    <fieldset disabled={adding}>
      <legend>Edition</legend>
      {#each editions as choice (choice.id)}
        <label class={{ chosen: edition === choice }}>
          <input
            type="radio"
            name="edition"
            checked={edition === choice}
            onchange={() => choose({ edition: choice })}
          />
          <span>
            <strong>{choice.name}</strong>
            <span class="muted">{choice.summary}</span>
          </span>
        </label>
      {/each}
    </fieldset>

    {#if edition}
      <fieldset class="levels" disabled={adding}>
        <legend>Level</legend>
        {#each edition.sizes as size, index}
          <label class={{ chosen: level === index + 1 }}>
            <input
              type="radio"
              name="level"
              checked={level === index + 1}
              onchange={() => choose({ level: index + 1 })}
            />
            <span>
              <strong>Level {index + 1}</strong>
              <span class="muted">{count(size)}</span>
            </span>
          </label>
        {/each}
      </fieldset>
    {/if}

    <p role="status">{done}</p>
    {#if error}
      <div class="error" role="alert">
        <p>{error}</p>
        <button onclick={load}>Try again</button>
      </div>
    {/if}

    {#if edition && level}
      <section aria-labelledby="list">
        <h2 id="list">{edition.name}, level {level}</h2>
        {#if preview}
          <p>
            There are {count(preview.words)} in this list,
            {#if preview.new.length === 0}
              and you have all of them already.
            {:else}
              of which <strong>{number(preview.new.length)}</strong>
              {preview.new.length === 1 ? "is" : "are"} new to you.
            {/if}
            {contents(edition, level)}
          </p>
        {:else if !error}
          <p class="muted">Comparing it with your vocabulary…</p>
        {/if}

        <dl>
          <dt>Made by</dt>
          <dd>{edition.made_by}. {@render link("Official site", edition.official_url)}</dd>
          <dt>Last revised</dt>
          <dd>{edition.revised}</dd>
          <dt>Copied from</dt>
          <dd>{@render link(edition.source, edition.source_url)}</dd>
        </dl>

        {#if preview && preview.new.length > 0}
          <h3>New words</h3>
          <!-- Can be focused, so that the keyboard can scroll it. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <ul aria-label="New words" tabindex="0">
            {#each preview.new as word (word.simplified)}
              <li>
                <span lang="zh-Hans">{word.simplified}</span>
                <span lang="zh-Latn-pinyin">{word.pinyin}</span>
                <span class="meaning">{word.meaning}</span>
              </li>
            {/each}
          </ul>

          {#if asking}
            <div
              class="question"
              role="group"
              aria-label="Add these words?"
              tabindex="-1"
              bind:this={question}
            >
              <p>
                Your vocabulary would grow from {count(preview.vocabulary)} to
                <strong>{number(after)}</strong>. It is backed up first, so you can take this back.
              </p>
              <div class="actions">
                <!-- First, because it appears where the button before was. A double click would
                     otherwise add the words. -->
                <button disabled={adding} onclick={() => (asking = false)}>Cancel</button>
                <button class="primary" disabled={adding} onclick={add}>
                  Add {count(preview.new.length)}
                </button>
              </div>
            </div>
          {:else}
            <button class="primary" onclick={ask}>Add to my vocabulary…</button>
          {/if}
        {/if}
      </section>
    {/if}
  </div>
</main>

<style>
  header {
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .column {
    max-width: 40rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  h2 {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 600;
  }

  h3 {
    margin: 0 0 0.25rem;
    font-size: 1rem;
    font-weight: 600;
  }

  p {
    margin: 0.5rem 0;
  }

  .muted {
    color: var(--muted);
  }

  .error {
    color: var(--error);
    overflow-wrap: anywhere;
  }

  fieldset {
    display: grid;
    gap: 0.5rem;
    margin: 1rem 0 0;
    padding: 0;
    border: 0;
  }

  .levels {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  legend {
    margin-bottom: 0.25rem;
    padding: 0;
    color: var(--muted);
  }

  label {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    padding: 0.6rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
  }

  label.chosen {
    border-color: var(--accent);
    background: var(--user);
  }

  label .muted {
    display: block;
    font-size: 0.875rem;
  }

  input {
    margin: 0;
    accent-color: var(--accent);
  }

  section {
    margin-top: 1rem;
    padding-top: 1.25rem;
    border-top: 1px solid var(--line);
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 0.25rem 1rem;
    margin: 0.75rem 0 1rem;
    font-size: 0.875rem;
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    text-decoration: underline;
  }

  ul {
    max-height: 16rem;
    margin: 0 0 1rem;
    padding: 0;
    border: 1px solid var(--line);
    overflow-y: auto;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 5rem 8rem minmax(0, 1fr);
    align-items: baseline;
    gap: 0.75rem;
    padding: 0.2rem 0.75rem;
    border-bottom: 1px solid var(--line);
  }

  .meaning {
    overflow: hidden;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .question {
    padding: 0.75rem 1rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
  }

  .question p {
    margin: 0;
  }

  .actions {
    display: flex;
    gap: 0.75rem;
    margin-top: 0.75rem;
  }
</style>
