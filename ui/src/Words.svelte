<script lang="ts">
  import { onMount } from "svelte";
  import {
    getLookups,
    getOutlook,
    ignoreWords,
    lookUp,
    searchWords,
    type Entry,
    type Outlook as Counts,
    type ReviewOrder,
    type SavedWord,
    type WordGroup,
  } from "./api";
  import Outlook from "./Outlook.svelte";
  import Readings from "./Readings.svelte";

  let {
    onback,
    onconstructions,
    onlists,
  }: { onback: () => void; onconstructions: () => void; onlists: () => void } = $props();

  /** How many more words are drawn each time the end of the list comes near. */
  const STEP = 200;

  let query = $state("");
  let onlyIgnored = $state(false);
  let order = $state<ReviewOrder>(null);
  /** The only words to list. Null for all of them. */
  let group = $state.raw<WordGroup | null>(null);
  /** What the search found. Undefined until the first answer. */
  let found = $state.raw<SavedWord[]>();
  /** What was searched for to find it. */
  let foundFor = $state("");
  let foundIn = $state.raw<WordGroup | null>(null);
  let error = $state("");
  let latest = 0;

  const words = $derived(onlyIgnored ? found?.filter((word) => word.ignored) : found);
  let drawn = $state(STEP);

  let ticked = $state.raw(new Set<string>());
  // Only what is in the list, which can change after something was ticked.
  const selected = $derived(
    new Set(words?.map((word) => word.simplified).filter((word) => ticked.has(word))),
  );
  const allSelected = $derived(!!words?.length && selected.size === words.length);

  let picked = $state<string>();
  const shown = $derived(found?.find((word) => word.simplified === picked));

  /** The last change, for taking it back. */
  let change = $state.raw<{ words: string[]; ignored: boolean }>();
  let changeError = $state("");
  let changing = $state(false);

  let list = $state<HTMLElement>();

  async function search(text: string, group: WordGroup | null, order: ReviewOrder) {
    const request = ++latest;
    try {
      const answer = await searchWords(text, group, order);
      if (request !== latest) return;
      found = answer;
      foundFor = text.trim();
      foundIn = group;
      error = "";
    } catch (e) {
      if (request === latest) error = String(e);
    }
  }

  $effect(() => {
    search(query, group, order);
  });

  let counts = $state.raw<Counts>();
  let countError = $state("");
  let latestCount = 0;

  async function count() {
    const request = ++latestCount;
    try {
      const answer = await getOutlook();
      if (request !== latestCount) return;
      counts = answer;
      countError = "";
      // A new day has started, so what was listed is due by now.
      const day = typeof group === "object" ? group?.day : undefined;
      if (day && !answer.days.some(({ date }) => date === day)) choose(null);
    } catch (e) {
      if (request === latestCount) countError = String(e);
    }
  }

  function refresh() {
    count();
    search(query, group, order);
  }

  onMount(() => {
    count();
    // Words come due while the page is open, and a new day starts.
    const timer = setInterval(refresh, 60_000);
    return () => clearInterval(timer);
  });

  function choose(which: WordGroup | null) {
    if (which === group) return;
    group = which;
    // Ignored words are in no group.
    onlyIgnored = false;
    restart();
  }

  function toTop() {
    drawn = STEP;
    list?.scrollTo?.({ top: 0 });
  }

  /** Back to the top, with nothing selected. */
  function restart() {
    ticked = new Set();
    toTop();
  }

  // The same words are listed, so they stay selected.
  function reorder() {
    order = order === null ? "soonest" : order === "soonest" ? "latest" : null;
    toTop();
  }

  function onscroll() {
    if (!list || !words || drawn >= words.length) return;
    if (list.scrollHeight - list.scrollTop - list.clientHeight < 1000) drawn += STEP;
  }

  function toggle(word: string) {
    const next = new Set(selected);
    if (!next.delete(word)) next.add(word);
    ticked = next;
  }

  const toggleAll = () =>
    (ticked = new Set(allSelected ? [] : words?.map((word) => word.simplified)));

  /** Returns whether it worked. */
  async function ignore(which: string[], ignored: boolean) {
    if (changing) return false;
    changing = true;
    try {
      // Only the ones that this changed, so that taking it back leaves the others alone.
      const changed = await ignoreWords(which, ignored);
      const now = new Set(changed);
      found = found?.map((word) => (now.has(word.simplified) ? { ...word, ignored } : word));
      // Otherwise the change before can still be taken back.
      if (changed.length > 0) change = { words: changed, ignored };
      changeError = "";
      // A search that was already on its way may have missed the change.
      refresh();
      return true;
    } catch (e) {
      changeError = String(e);
      return false;
    } finally {
      changing = false;
    }
  }

  async function ignoreSelected(ignored: boolean) {
    if (await ignore([...selected], ignored)) ticked = new Set();
  }

  async function undo() {
    if (change && (await ignore(change.words, !change.ignored))) change = undefined;
  }

  const plural = (n: number) => `${n.toLocaleString("en-US")} ${n === 1 ? "word" : "words"}`;

  const groups = { new: "new", due: "due now", week: "due in the next 7 days", later: "due later" };

  function groupName(group: WordGroup) {
    if (typeof group === "string") return groups[group];
    const [year, month, day] = group.day.split("-").map(Number);
    const date = new Date(year, month - 1, day);
    return `due on ${date.toLocaleDateString("en-US", { month: "short", day: "numeric" })}`;
  }

  /** What the vocabulary itself has, for when the dictionary isn't there. */
  const own = ({ traditional, pinyin, meaning }: SavedWord): Entry[] => [
    { traditional, pinyin, definitions: meaning.split("; ").filter(Boolean) },
  ];

  const states = {
    new: "New",
    learning: "Learning",
    review: "In review",
    relearning: "Relearning",
  };

  const orders = { soonest: "soonest first", latest: "latest first" };

  /** When a word is due, for the list. */
  function due({ due }: SavedWord) {
    if (!due) return "New";
    const at = new Date(due);
    if (at <= new Date()) return "Due";
    const year = at.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
    return `Due ${at.toLocaleDateString("en-US", { month: "short", day: "numeric", year })}`;
  }

  const time = (at: string) =>
    new Date(at).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" });
</script>

<svelte:window onfocus={refresh} />

<main>
  <header>
    <button onclick={onback}>← Back</button>
    <h1>Words</h1>
    <button class="constructions" onclick={onconstructions}>Constructions</button>
    <button onclick={onlists}>Add a word list…</button>
  </header>

  {#if error}
    <div class="error" role="alert">
      <p>{error}</p>
      <button onclick={() => search(query, group, order)}>Try again</button>
    </div>
  {/if}

  {#if words && found}
    {#if found.length === 0 && foundFor === "" && query.trim() === "" && !foundIn && !group}
      <p class="empty">There are no words in the vocabulary database yet.</p>
    {:else}
      {#if countError}
        <p class="error" role="alert">Couldn’t count the words: {countError}</p>
      {/if}
      {#if counts}
        <Outlook outlook={counts} {group} onchoose={choose} />
      {/if}

      <div class="tools">
        <input
          type="search"
          aria-label="Search"
          placeholder="Characters, pinyin or English"
          autocomplete="off"
          spellcheck="false"
          bind:value={query}
          oninput={restart}
        />
        <label>
          <input
            type="checkbox"
            bind:checked={onlyIgnored}
            onchange={() => {
              // They are in no group.
              group = null;
              restart();
            }}
          />
          Only ignored words
        </label>
      </div>

      <div class="actions">
        <label>
          <input
            type="checkbox"
            checked={allSelected}
            indeterminate={selected.size > 0 && !allSelected}
            disabled={words.length === 0}
            onchange={toggleAll}
          />
          Select all
        </label>
        {#if selected.size > 0}
          <span>{plural(selected.size)} selected</span>
          <button disabled={changing} onclick={() => ignoreSelected(true)}>Ignore selected</button>
          <button disabled={changing} onclick={() => ignoreSelected(false)}>
            Stop ignoring selected
          </button>
        {:else}
          <span class="muted">{plural(words.length)}</span>
        {/if}
        {#if group}
          <span>Only words that are {groupName(group)}</span>
          <button onclick={() => choose(null)}>Show all words</button>
        {/if}
        <span class="status" role="status">
          {#if change}
            {change.ignored ? "Ignored" : "Stopped ignoring"} {plural(change.words.length)}.
          {/if}
        </span>
        {#if change}
          <button disabled={changing} onclick={undo}>Undo</button>
        {/if}
      </div>
      {#if changeError}
        <p class="error" role="alert">Couldn’t change the words: {changeError}</p>
      {/if}

      <div class="columns">
        <!-- The list is never empty without saying why. -->
        {#if words.length === 0}
          <p class="empty">
            {#if foundIn}
              No words{foundFor === "" ? "" : ` that match “${foundFor}”`} are {groupName(foundIn)}.
            {:else}
              {foundFor === "" ? "No words are ignored." : `Nothing matches “${foundFor}”.`}
            {/if}
          </p>
        {:else}
          <div class="list">
            <div class="head">
              <span>Word</span>
              <span>Pinyin</span>
              <span>Meaning</span>
              <button
                aria-label="Next review, {order ? orders[order] : 'not sorted'}"
                title="Sort by next review"
                onclick={reorder}>
                Next review
                <span class="arrow">{order === "soonest" ? "↑" : order === "latest" ? "↓" : "↕"}</span>
              </button>
            </div>
            <ul bind:this={list} {onscroll} aria-label="Words">
              {#each words.slice(0, drawn) as word (word.simplified)}
                <li class={{ ignored: word.ignored, picked: picked === word.simplified }}>
                  <input
                    type="checkbox"
                    aria-label="Select {word.simplified}"
                    checked={selected.has(word.simplified)}
                    onchange={() => toggle(word.simplified)}
                  />
                  <button
                    class="word"
                    lang="zh-Hans"
                    aria-pressed={picked === word.simplified}
                    onclick={() => (picked = word.simplified)}>{word.simplified}</button>
                  <span class="pinyin" lang="zh-Latn-pinyin">{word.pinyin}</span>
                  <span class="meaning">{word.meaning}</span>
                  {#if word.ignored}
                    <span class="mark">Ignored</span>
                  {:else}
                    <span class="due">{due(word)}</span>
                  {/if}
                </li>
              {/each}
            </ul>
          </div>
        {/if}

        <aside aria-label="Word">
          {#if shown}
            {#key shown.simplified}
              <h2 lang="zh-Hans">{shown.simplified}</h2>
              {#if shown.traditional && shown.traditional !== shown.simplified}
                <p class="muted">Traditional: <span lang="zh-Hant">{shown.traditional}</span></p>
              {/if}
              {#await lookUp(shown.simplified)}
                <Readings entries={own(shown)} />
              {:then { entries }}
                <Readings {entries} />
              {:catch}
                <Readings entries={own(shown)} />
              {/await}
              {#if shown.ignored}
                <p class="muted">Ignored, so it won’t be practised.</p>
              {/if}
              <p>
                {states[shown.state]}{#if shown.due}, {new Date(shown.due) <= new Date()
                    ? "due since"
                    : "due"} {time(shown.due)}{/if}
              </p>
              <button
                disabled={changing}
                onclick={() => shown && ignore([shown.simplified], !shown.ignored)}>
                {shown.ignored ? "Stop ignoring" : "Ignore"}
              </button>

              <section>
                <h3>Looked up</h3>
                {#await getLookups(shown.simplified) then lookups}
                  {#if lookups.length === 0}
                    <p>Never</p>
                  {:else}
                    <ul class="lookups" aria-label="Looked up">
                      {#each lookups as at}<li>{time(at)}</li>{/each}
                    </ul>
                  {/if}
                {:catch failure}
                  <p class="error" role="alert">Couldn’t read when: {failure}</p>
                {/await}
              </section>
            {/key}
          {:else}
            <p class="muted">Click a word to see its meanings, and when it was looked up.</p>
          {/if}
        </aside>
      </div>
    {/if}
  {/if}
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100dvh;
  }

  header {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .constructions {
    margin-left: auto;
  }

  h1 {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 600;
  }

  p {
    margin: 0.25rem 0;
  }

  .muted {
    color: var(--muted);
  }

  .error {
    margin: 0.5rem 1rem;
    color: var(--error);
    overflow-wrap: anywhere;
  }

  .empty {
    margin: 0;
    padding: 1.5rem 1rem;
    color: var(--muted);
  }

  .tools,
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1rem;
    padding: 0.75rem 1rem 0;
  }

  .actions {
    min-height: 3.25rem;
    padding-block: 0.5rem;
    font-size: 0.875rem;
  }

  .actions button {
    padding: 0.2rem 0.7rem;
  }

  input[type="search"] {
    flex: 1;
    min-width: 12rem;
    max-width: 30rem;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  input[type="checkbox"] {
    width: 1rem;
    height: 1rem;
    margin: 0;
    accent-color: var(--accent);
  }

  .columns {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1fr) 17rem;
    min-height: 0;
    border-top: 1px solid var(--line);
  }

  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .list > ul {
    flex: 1;
    min-height: 0;
  }

  ul {
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  li,
  .head {
    display: grid;
    grid-template-columns: 1rem 7rem 9rem minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.75rem;
    padding: 0.25rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  li {
    position: relative;
  }

  .head {
    color: var(--muted);
    font-size: 0.8125rem;
  }

  /* Past the column of checkboxes, which has no name. */
  .head > :first-child {
    grid-column: 2;
  }

  .head button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
  }

  .head button:hover {
    color: var(--text);
  }

  .arrow {
    display: inline-block;
    width: 1em;
    text-align: center;
  }

  li:hover {
    background: var(--hover);
  }

  li.picked {
    background: var(--user);
  }

  /* Above the word's button, which covers the whole row. */
  li input {
    z-index: 1;
  }

  .word {
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
  }

  .word::after {
    position: absolute;
    inset: 0;
    content: "";
  }

  .pinyin {
    color: var(--accent);
  }

  li .pinyin,
  .meaning {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ignored .word,
  .ignored .pinyin,
  .ignored .meaning {
    color: var(--muted);
  }

  .mark {
    padding: 0 0.5rem;
    border: 1px solid var(--control-line);
    border-radius: 1rem;
    color: var(--muted);
    font-size: 0.75rem;
  }

  .due {
    color: var(--muted);
    font-size: 0.8125rem;
  }

  aside {
    min-height: 0;
    padding: 1rem 1.25rem;
    border-left: 1px solid var(--line);
    background: var(--surface);
    overflow-y: auto;
    overflow-wrap: anywhere;
  }

  h2 {
    margin: 0;
    font-size: 2rem;
    font-weight: 600;
    line-height: 1.3;
  }

  aside > button {
    margin-top: 0.5rem;
  }

  section {
    margin-top: 1.25rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--line);
    font-size: 0.875rem;
  }

  section .error {
    margin-inline: 0;
  }

  h3 {
    margin: 0;
    color: var(--muted);
    font-size: inherit;
    font-weight: 400;
  }

  .lookups li {
    display: block;
    padding: 0.125rem 0;
    border: 0;
    background: none;
  }

  @media (max-width: 48rem) {
    .columns {
      grid-template-rows: minmax(0, 3fr) minmax(0, 2fr);
      grid-template-columns: minmax(0, 1fr);
    }

    aside {
      border-top: 1px solid var(--line);
      border-left: 0;
    }

    li,
    .head {
      grid-template-columns: 1rem 5rem 7rem minmax(0, 1fr) auto;
    }
  }
</style>
