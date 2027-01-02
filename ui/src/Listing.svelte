<script lang="ts" generics="T extends Standing & { pinyin: string; meaning: string }">
  import { onMount, untrack, type Snippet } from "svelte";
  import type { Outlook as Counts, ReviewGroup, ReviewOrder, Standing } from "./api";
  import Outlook from "./Outlook.svelte";

  // The table of the words, and that of the constructions. Below, both are called words.
  let {
    noun,
    active,
    selectable = false,
    key,
    title,
    search: find,
    outlook,
    ignore: save,
    about,
    more,
    hint,
  }: {
    /** What one of them is called. */
    noun: string;
    /** Whether the table can be seen. It keeps its state while it can't. */
    active: boolean;
    /** Whether several can be selected, to ignore them at once. */
    selectable?: boolean;
    /** What identifies one of them. */
    key: (item: T) => string;
    title: (item: T) => string;
    search: (query: string, group: ReviewGroup | null, order: ReviewOrder) => Promise<T[]>;
    outlook: () => Promise<Counts>;
    /** Gives the keys of those that this changed. */
    ignore: (keys: string[], ignored: boolean) => Promise<string[]>;
    /** What the panel says about one of them, and what comes after that and when it is due. */
    about: Snippet<[T]>;
    more?: Snippet<[T]>;
    /** What the panel says while none is chosen. */
    hint: string;
  } = $props();

  const nouns = $derived(`${noun}s`);

  const capital = (text: string) => text[0].toUpperCase() + text.slice(1);

  /** How many more words are drawn each time the end of the list comes near. */
  const STEP = 200;

  let query = $state("");
  let onlyIgnored = $state(false);
  let order = $state<ReviewOrder>(null);
  /** The only words to list. Null for all of them. */
  let group = $state.raw<ReviewGroup | null>(null);
  /** What the search found. Undefined until the first answer. */
  let found = $state.raw<T[]>();
  /** What was searched for to find it. */
  let foundFor = $state("");
  let foundIn = $state.raw<ReviewGroup | null>(null);
  let error = $state("");
  let latest = 0;

  const words = $derived(onlyIgnored ? found?.filter((word) => word.ignored) : found);
  let drawn = $state(STEP);

  let ticked = $state.raw(new Set<string>());
  // Only what is in the list, which can change after something was ticked.
  const selected = $derived(
    new Set(words?.map(key).filter((word) => ticked.has(word))),
  );
  const allSelected = $derived(!!words?.length && selected.size === words.length);

  let picked = $state<string>();
  const shown = $derived(found?.find((word) => key(word) === picked));

  /** The last change, for taking it back. */
  let change = $state.raw<{ words: string[]; ignored: boolean }>();
  let changeError = $state("");
  let changing = $state(false);

  let list = $state<HTMLElement>();

  async function search(text: string, group: ReviewGroup | null, order: ReviewOrder) {
    const request = ++latest;
    try {
      const answer = await find(text, group, order);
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
      const answer = await outlook();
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
    const timer = setInterval(refreshIfSeen, 60_000);
    return () => clearInterval(timer);
  });

  function refreshIfSeen() {
    if (active) refresh();
  }

  // Something may have been practised since it was last seen.
  let wasActive = untrack(() => active);
  $effect(() => {
    if (active && !wasActive) untrack(refresh);
    wasActive = active;
  });

  function choose(which: ReviewGroup | null) {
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
    (ticked = new Set(allSelected ? [] : words?.map(key)));

  /** Returns whether it worked. */
  async function ignore(which: string[], ignored: boolean) {
    if (changing) return false;
    changing = true;
    try {
      // Only the ones that this changed, so that taking it back leaves the others alone.
      const changed = await save(which, ignored);
      const now = new Set(changed);
      found = found?.map((word) => (now.has(key(word)) ? { ...word, ignored } : word));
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

  const plural = (n: number) => `${n.toLocaleString("en-US")} ${n === 1 ? noun : nouns}`;

  const groups = { new: "new", due: "due now", week: "due in the next 7 days", later: "due later" };

  function groupName(group: ReviewGroup) {
    if (typeof group === "string") return groups[group];
    const [year, month, day] = group.day.split("-").map(Number);
    const date = new Date(year, month - 1, day);
    return `due on ${date.toLocaleDateString("en-US", { month: "short", day: "numeric" })}`;
  }

  const states = {
    new: "New",
    learning: "Learning",
    review: "In review",
    relearning: "Relearning",
  };

  const orders = { soonest: "soonest first", latest: "latest first" };

  /** When a word is due, for the list. */
  function due({ due }: T) {
    if (!due) return "New";
    const at = new Date(due);
    if (at <= new Date()) return "Due";
    const year = at.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
    return `Due ${at.toLocaleDateString("en-US", { month: "short", day: "numeric", year })}`;
  }

  const time = (at: string) =>
    new Date(at).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" });
</script>

<svelte:window onfocus={refreshIfSeen} />

<div class="table">
  {#if error}
    <div class="error" role="alert">
      <p>{error}</p>
      <button onclick={() => search(query, group, order)}>Try again</button>
    </div>
  {/if}

  {#if words && found}
    {#if found.length === 0 && foundFor === "" && query.trim() === "" && !foundIn && !group}
      <p class="empty">There are no {nouns} in the vocabulary database yet.</p>
    {:else}
      {#if countError}
        <p class="error" role="alert">Couldn’t count the {nouns}: {countError}</p>
      {/if}
      {#if counts}
        <Outlook outlook={counts} {noun} {group} onchoose={choose} />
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
        {#if selectable}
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
            Only ignored {nouns}
          </label>
        {/if}
      </div>

      <div class="actions">
        {#if selectable}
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
        {/if}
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
          <span>Only {nouns} that are {groupName(group)}</span>
          <button onclick={() => choose(null)}>Show all {nouns}</button>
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
        <p class="error" role="alert">Couldn’t change the {nouns}: {changeError}</p>
      {/if}

      <div class="columns">
        <!-- The list is never empty without saying why. -->
        {#if words.length === 0}
          <p class="empty">
            {#if foundIn}
              No {nouns}{foundFor === "" ? "" : ` that match “${foundFor}”`} are {groupName(foundIn)}.
            {:else}
              {foundFor === "" ? `No ${nouns} are ignored.` : `Nothing matches “${foundFor}”.`}
            {/if}
          </p>
        {:else}
          <div class={{ list: true, selectable }}>
            <div class="head">
              <span>{capital(noun)}</span>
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
            <ul bind:this={list} {onscroll} aria-label={capital(nouns)}>
              {#each words.slice(0, drawn) as word (key(word))}
                <li class={{ ignored: word.ignored, picked: picked === key(word) }}>
                  {#if selectable}
                    <input
                      type="checkbox"
                      aria-label="Select {title(word)}"
                      checked={selected.has(key(word))}
                      onchange={() => toggle(key(word))}
                    />
                  {/if}
                  <button
                    class="word"
                    lang="zh-Hans"
                    aria-pressed={picked === key(word)}
                    onclick={() => (picked = key(word))}>{title(word)}</button>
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

        <aside aria-label={capital(noun)}>
          {#if shown}
            {#key key(shown)}
              <h2 lang="zh-Hans">{title(shown)}</h2>
              {@render about(shown)}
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
                onclick={() => shown && ignore([key(shown)], !shown.ignored)}>
                {shown.ignored ? "Stop ignoring" : "Ignore"}
              </button>
              {@render more?.(shown)}
            {/key}
          {:else}
            <p class="muted">{hint}</p>
          {/if}
        </aside>
      </div>
    {/if}
  {/if}
</div>

<style>
  .table {
    display: flex;
    flex-direction: column;
    height: 100%;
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
    /* Patterns are longer than words. */
    grid-template-columns: 12rem 12rem minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.75rem;
    padding: 0.25rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .selectable li,
  .selectable .head {
    grid-template-columns: 1rem 7rem 9rem minmax(0, 1fr) auto;
  }

  li {
    position: relative;
  }

  .head {
    color: var(--muted);
    font-size: 0.8125rem;
  }

  /* Past the column of checkboxes, which has no name. */
  .selectable .head > :first-child {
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
      grid-template-columns: 9rem 8rem minmax(0, 1fr) auto;
    }

    .selectable li,
    .selectable .head {
      grid-template-columns: 1rem 5rem 7rem minmax(0, 1fr) auto;
    }
  }
</style>
