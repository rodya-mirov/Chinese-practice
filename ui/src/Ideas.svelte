<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    addOriginalIdeas,
    getIdeaExample,
    getIdeas,
    saveIdeas,
    startIdeasOver,
    type GivenIdeas,
    type Ideas,
  } from "./api";
  import IdeaRow from "./IdeaRow.svelte";

  let { onback }: { onback: () => void } = $props();

  type List = keyof Ideas;
  const lists: { list: List; part: keyof GivenIdeas; name: string; hint: string }[] = [
    { list: "people", part: "person", name: "Who", hint: "a baker" },
    { list: "places", part: "place", name: "Where", hint: "in a bakery" },
    { list: "situations", part: "situation", name: "What happens", hint: "someone burns the bread" },
  ];

  /** An idea in a list. It keeps its id when its text changes, so that it stays the same row. */
  interface Row {
    id: number;
    text: string;
  }
  type Rows = Record<List, Row[]>;

  let rows = $state.raw<Rows>();
  let nextId = 0;
  let loadError = $state("");
  let error = $state("");
  let example = $state("");
  /** What was done last, and the rows before it if it can be undone. */
  let done = $state.raw<{ message: string; before?: Rows }>();
  let added = $state<Record<List, string>>({ people: "", places: "", situations: "" });
  let addErrors = $state<Record<List, string>>({ people: "", places: "", situations: "" });

  let undoButton = $state<HTMLElement>();
  let latestExample = 0;

  // One change after the other, so that each starts from what the last one saved.
  let queue: Promise<unknown> = Promise.resolve();
  function inTurn(change: () => Promise<void>) {
    const turn = queue.then(change);
    queue = turn.catch(() => {});
    return turn;
  }

  /** Shows an example, with an idea that was just written if there is one. */
  async function showExample(given: GivenIdeas = {}) {
    const request = ++latestExample;
    const text = await getIdeaExample(given);
    if (request === latestExample) example = text;
  }

  const perList = <T,>(get: (list: List) => T) =>
    Object.fromEntries(lists.map(({ list }) => [list, get(list)])) as Record<List, T>;

  /** Rows for ideas from the backend. Those that are there already stay the same. */
  const rowsFor = (ideas: Ideas, now?: Rows): Rows =>
    perList((list) =>
      ideas[list].map((text) => now?.[list].find((row) => row.text === text) ?? { id: nextId++, text }),
    );

  async function store(next: Rows) {
    const saved = await saveIdeas(perList((list) => next[list].map(({ text }) => text)));
    rows = perList((list) => next[list].map(({ id }, place) => ({ id, text: saved[list][place] })));
  }

  async function load() {
    try {
      rows = rowsFor(await getIdeas());
      loadError = "";
      await showExample();
    } catch (e) {
      loadError = String(e);
    }
  }

  const add = (list: List, part: keyof GivenIdeas) =>
    inTurn(async () => {
      const text = added[list];
      addErrors[list] = error = "";
      try {
        await store({ ...rows!, [list]: [...rows![list], { id: nextId++, text }] });
      } catch (e) {
        addErrors[list] = String(e);
        return;
      }
      added[list] = "";
      done = undefined;
      showExample({ [part]: text });
    });

  const edit = (list: List, part: keyof GivenIdeas, id: number, text: string) =>
    inTurn(async () => {
      const row = rows![list].find((row) => row.id === id);
      // Enter and then leaving the idea both save it, and it can be deleted by then.
      if (!row || row.text === text) return;
      error = "";
      await store({ ...rows!, [list]: rows![list].map((row) => (row.id === id ? { id, text } : row)) });
      done = undefined;
      showExample({ [part]: text });
    });

  /** Runs something that can only fail for the page as a whole. */
  const change = (action: () => Promise<typeof done>) =>
    inTurn(async () => {
      error = "";
      try {
        done = await action();
      } catch (e) {
        error = String(e);
        return;
      }
      showExample();
      await tick();
      // What was clicked may be gone.
      if (document.activeElement === document.body) undoButton?.focus();
    });

  const remove = (list: List, id: number) =>
    change(async () => {
      const before = rows!;
      const row = before[list].find((row) => row.id === id);
      if (!row) return done;
      await store({ ...before, [list]: before[list].filter((row) => row.id !== id) });
      return { message: `Deleted “${row.text}”.`, before };
    });

  const undo = (before: Rows) =>
    change(async () => {
      // An edit was still being saved when this was clicked, and would be lost.
      if (done?.before !== before) return done;
      await store(before);
      return { message: "Undone." };
    });

  const addOriginals = () =>
    change(async () => {
      const before = rows!;
      rows = rowsFor(await addOriginalIdeas(), before);
      const count = (rows: Rows) => lists.reduce((sum, { list }) => sum + rows[list].length, 0);
      const more = count(rows) - count(before);
      if (more === 0) return { message: "None of the originals were missing." };
      return { message: `Added ${more} ${more === 1 ? "idea" : "ideas"} back.`, before };
    });

  const startOver = () =>
    change(async () => {
      rows = rowsFor(await startIdeasOver());
      loadError = "";
      return undefined;
    });

  onMount(() => {
    load();
  });
</script>

<main>
  <header>
    <button onclick={onback}>← Back</button>
    <p class="done" role="status">{done?.message ?? ""}</p>
    {#if done?.before}
      <button bind:this={undoButton} onclick={() => done?.before && undo(done.before)}>Undo</button>
    {/if}
  </header>

  <div class="scroller">
    <div class="column">
      <h1>Story ideas</h1>
      <p>
        Each new story draws one idea from each list. Click an idea to change it. Changes count from
        the next story.
      </p>
      {#if error}
        <p class="error" role="alert">{error}</p>
      {/if}

      {#if loadError}
        <div class="error" role="alert">
          <p>{loadError}</p>
          <p>Until this is solved, stories use the ideas that came with the app.</p>
        </div>
        <button onclick={load}>Try again</button>
        <button onclick={startOver}>Start over with the originals</button>
        <p class="muted">Starting over keeps the old file under another name.</p>
      {:else if rows}
        <section class="example" aria-label="Example">
          <p>{example}</p>
          <button onclick={() => showExample()}>Another example</button>
        </section>

        <div class="lists">
          {#each lists as { list, part, name, hint } (list)}
            <section aria-label={name}>
              <h2>{name}</h2>
              <ul>
                {#each rows[list] as { id, text } (id)}
                  <IdeaRow
                    idea={text}
                    onsave={(text) => edit(list, part, id, text)}
                    ondelete={() => remove(list, id)}
                  />
                {/each}
              </ul>
              <form
                onsubmit={(event) => {
                  event.preventDefault();
                  add(list, part);
                }}
              >
                <input
                  type="text"
                  aria-label="New idea for “{name}”"
                  placeholder={hint}
                  autocomplete="off"
                  bind:value={added[list]}
                />
                <button disabled={added[list].trim() === ""}>Add</button>
              </form>
              {#if addErrors[list]}
                <p class="error" role="alert">{addErrors[list]}</p>
              {/if}
            </section>
          {/each}
        </div>

        <button onclick={addOriginals}>Add back the originals</button>
      {/if}
    </div>
  </div>
</main>

<style>
  main {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100dvh;
  }

  header {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .done {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    color: var(--muted);
    text-align: right;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .scroller {
    overflow-y: auto;
  }

  .column {
    max-width: 72rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  h2 {
    margin: 0 0 0.25rem;
    font-size: 1.1rem;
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

  .example {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin: 1rem 0 1.5rem;
    padding: 0.5rem 1rem;
    border: 1px solid var(--line);
    border-radius: 0.5rem;
    background: var(--surface);
  }

  .example p {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .example button {
    flex: none;
  }

  .lists {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(19rem, 100%), 1fr));
    gap: 1.5rem;
    margin-bottom: 1.5rem;
  }

  ul {
    margin: 0 0 0.5rem;
    padding: 0;
    list-style: none;
  }

  form {
    display: flex;
    gap: 0.5rem;
  }

  form input {
    flex: 1;
    min-width: 0;
    padding: 0.375rem 0.5rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  form button {
    padding-block: 0.375rem;
  }
</style>
