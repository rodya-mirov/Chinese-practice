<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    addOriginalIdeas,
    createPack,
    getIdeaExample,
    getIdeas,
    getOriginalIdeas,
    saveIdeas,
    startIdeasOver,
    type GivenIdeas,
    type Pack,
  } from "./api";
  import IdeaRow from "./IdeaRow.svelte";

  let { onback }: { onback: () => void } = $props();

  type List = "people" | "places" | "situations";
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
  interface PackRows {
    id: string;
    name: string;
    rows: Rows;
  }

  let packs = $state.raw<PackRows[]>();
  /** The packs as they come with the app. */
  let originals = $state.raw<Pack[]>([]);
  /** The id of the pack that is shown. */
  let showing = $state("");
  const shown = $derived(packs?.find(({ id }) => id === showing) ?? packs?.[0]);
  const deleted = $derived(originals.filter(({ id }) => !packs?.some((pack) => pack.id === id)));
  /** The name that is being typed, for a pack or for a new one. */
  let naming = $state<{ id?: string; name: string; error: string }>();
  /** The id of the pack that may be deleted, once that is confirmed. */
  let deleting = $state<string>();

  let nextId = 0;
  let loadError = $state("");
  let error = $state("");
  /** Null if the pack doesn't have enough ideas for one. */
  let example = $state<string | null>("");
  /** What was done last. If it can be undone, also the packs before it and which one was shown. */
  let done = $state.raw<{ message: string; before?: { packs: PackRows[]; showing: string } }>();
  let added = $state<Record<List, string>>({ people: "", places: "", situations: "" });
  let addErrors = $state<Record<List, string>>({ people: "", places: "", situations: "" });

  let undoButton = $state<HTMLElement>();
  let select = $state<HTMLElement>();
  let deleteButton = $state<HTMLElement>();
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
    if (!shown) return;
    const request = ++latestExample;
    const text = await getIdeaExample(shown.id, given);
    if (request === latestExample) example = text;
  }

  function show(id: string) {
    showing = id;
    naming = deleting = undefined;
    error = "";
    addErrors = { people: "", places: "", situations: "" };
    showExample();
  }

  const perList = <T,>(get: (list: List) => T) =>
    Object.fromEntries(lists.map(({ list }) => [list, get(list)])) as Record<List, T>;

  /** Rows for ideas from the backend. Those that are there already stay the same. */
  const rowsFor = (found: Pack[], now?: PackRows[]): PackRows[] =>
    found.map((pack) => {
      const rows = now?.find(({ id }) => id === pack.id)?.rows;
      const row = (list: List, text: string) =>
        rows?.[list].find((row) => row.text === text) ?? { id: nextId++, text };
      return {
        id: pack.id,
        name: pack.name,
        rows: perList((list) => pack[list].map((text) => row(list, text))),
      };
    });

  async function store(next: PackRows[]) {
    const texts = (rows: Rows) => perList((list) => rows[list].map(({ text }) => text));
    const saved = await saveIdeas(next.map(({ id, name, rows }) => ({ id, name, ...texts(rows) })));
    packs = next.map(({ id, rows }, i) => ({
      id,
      name: saved[i].name,
      rows: perList((list) => rows[list].map(({ id }, j) => ({ id, text: saved[i][list][j] }))),
    }));
  }

  /** The packs with one list of one of them changed. */
  const withList = (pack: string, list: List, change: (rows: Row[]) => Row[]) =>
    packs!.map((other) =>
      other.id === pack
        ? { ...other, rows: { ...other.rows, [list]: change(other.rows[list]) } }
        : other,
    );

  const rowsOf = (pack: string, list: List) =>
    packs!.find(({ id }) => id === pack)?.rows[list] ?? [];

  async function load() {
    try {
      originals = await getOriginalIdeas();
      packs = rowsFor(await getIdeas());
      loadError = "";
      await showExample();
    } catch (e) {
      loadError = String(e);
    }
  }

  const add = (pack: string, list: List, part: keyof GivenIdeas) =>
    inTurn(async () => {
      const text = added[list];
      addErrors[list] = error = "";
      try {
        await store(withList(pack, list, (rows) => [...rows, { id: nextId++, text }]));
      } catch (e) {
        addErrors[list] = String(e);
        return;
      }
      added[list] = "";
      done = undefined;
      showExample({ [part]: text });
    });

  const edit = (pack: string, list: List, part: keyof GivenIdeas, id: number, text: string) =>
    inTurn(async () => {
      const row = rowsOf(pack, list).find((row) => row.id === id);
      // Enter and then leaving the idea both save it, and it can be deleted by then.
      if (!row || row.text === text) return;
      error = "";
      await store(
        withList(pack, list, (rows) => rows.map((row) => (row.id === id ? { id, text } : row))),
      );
      done = undefined;
      // Another pack can be shown by then.
      showExample(shown?.id === pack ? { [part]: text } : {});
    });

  /** Runs something that can only fail for the page as a whole. */
  const change = (action: () => Promise<typeof done>, toUndo = false) =>
    inTurn(async () => {
      error = "";
      try {
        done = await action();
      } catch (e) {
        error = String(e);
        return;
      }
      // The pack that was being renamed may not be the one that is shown any more.
      if (naming?.id !== undefined && naming.id !== shown?.id) naming = undefined;
      showExample();
      await tick();
      // What was clicked may be gone.
      if (toUndo || document.activeElement === document.body) (undoButton ?? select)?.focus();
    });

  const remove = (pack: string, list: List, id: number) =>
    change(async () => {
      const before = { packs: packs!, showing: pack };
      const row = rowsOf(pack, list).find((row) => row.id === id);
      if (!row) return done;
      await store(withList(pack, list, (rows) => rows.filter((row) => row.id !== id)));
      return { message: `Deleted “${row.text}”.`, before };
    });

  function rename(pack: { id?: string; name: string }) {
    deleting = undefined;
    naming = { ...pack, error: "" };
  }

  function askToDelete(id: string) {
    naming = undefined;
    deleting = id;
  }

  function keepPack() {
    deleting = undefined;
    deleteButton?.focus();
  }

  const countIdeas = ({ rows }: PackRows) => {
    const count = lists.reduce((sum, { list }) => sum + rows[list].length, 0);
    return `${count} ${count === 1 ? "idea" : "ideas"}`;
  };

  const removePack = (id: string) =>
    change(async () => {
      deleting = undefined;
      const before = { packs: packs!, showing: id };
      const pack = packs!.find((pack) => pack.id === id);
      if (!pack) return done;
      await store(packs!.filter((pack) => pack.id !== id));
      return { message: `Deleted the pack “${pack.name}”.`, before };
    }, true);

  const undo = (before: { packs: PackRows[]; showing: string }) =>
    change(async () => {
      // An edit was still being saved when this was clicked, and would be lost.
      if (done?.before !== before) return done;
      await store(before.packs);
      showing = before.showing;
      return { message: "Undone." };
    });

  const addOriginals = (id: string, name: string) =>
    change(async () => {
      const before = { packs: packs!, showing: shown!.id };
      const count = () => lists.reduce((sum, { list }) => sum + rowsOf(id, list).length, 0);
      const had = count();
      packs = rowsFor(await addOriginalIdeas(id), packs);
      showing = id;
      const more = count() - had;
      if (had === 0) return { message: `Added the pack “${name}” back.`, before };
      if (more === 0) return { message: "None of the originals were missing." };
      return { message: `Added ${more} ${more === 1 ? "idea" : "ideas"} back.`, before };
    });

  const startOver = () =>
    change(async () => {
      packs = rowsFor(await startIdeasOver());
      loadError = "";
      return undefined;
    });

  const saveName = () =>
    inTurn(async () => {
      if (!naming) return;
      const { id, name } = naming;
      naming.error = error = "";
      try {
        if (id === undefined) {
          packs = rowsFor(await createPack(name), packs);
          showing = packs.at(-1)!.id;
        } else {
          await store(packs!.map((pack) => (pack.id === id ? { ...pack, name } : pack)));
        }
      } catch (e) {
        if (naming) naming.error = String(e);
        return;
      }
      naming = undefined;
      done = undefined;
      showExample();
      await tick();
      select?.focus();
    });

  function stopNaming() {
    naming = undefined;
    select?.focus();
  }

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
        Each new story draws one idea from each list of the pack that is chosen for it. Click an idea
        to change it. Changes count from the next story.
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
      {:else if shown}
        <div class="bar">
          <label>
            Pack
            <select
              bind:this={select}
              value={shown.id}
              onchange={(event) => show(event.currentTarget.value)}
            >
              {#each packs as { id, name } (id)}
                <option value={id}>{name}</option>
              {/each}
            </select>
          </label>
          <button onclick={() => rename({ id: shown.id, name: shown.name })}>
            Rename
          </button>
          <button bind:this={deleteButton} onclick={() => askToDelete(shown.id)}>Delete pack…</button>
          <button onclick={() => rename({ name: "" })}>New pack</button>
        </div>
        {#if deleting === shown.id}
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <div
            class="question"
            role="group"
            aria-label="Delete this pack?"
            tabindex="-1"
            onkeydown={(event) => event.key === "Escape" && keepPack()}
            {@attach (question) => question.focus()}
          >
            <p>Delete the pack “{shown.name}”, with its {countIdeas(shown)}?</p>
            <div class="bar">
              <button class="primary" onclick={() => removePack(shown.id)}>Delete “{shown.name}”</button>
              <button onclick={keepPack}>Cancel</button>
            </div>
          </div>
        {/if}
        {#if naming}
          <form
            class="naming"
            onsubmit={(event) => {
              event.preventDefault();
              saveName();
            }}
          >
            <input
              type="text"
              aria-label={naming.id === undefined ? "Name of the new pack" : "New name of the pack"}
              placeholder="Name"
              autocomplete="off"
              bind:value={naming.name}
              onkeydown={(event) => {
                if (event.key === "Escape" && !event.isComposing && event.keyCode !== 229) stopNaming();
              }}
              {@attach (input) => input.focus()}
            />
            <button class="primary" disabled={naming.name.trim() === ""}>
              {naming.id === undefined ? "Create" : "Save"}
            </button>
            <button type="button" onclick={stopNaming}>Cancel</button>
          </form>
          {#if naming.error}
            <p class="error" role="alert">{naming.error}</p>
          {/if}
        {/if}

        <section class="example" aria-label="Example">
          {#if example === null}
            <p class="muted">Stories can use this pack once each list has an idea.</p>
          {:else}
            <p>{example}</p>
            <button onclick={() => showExample()}>Another example</button>
          {/if}
        </section>

        <div class="lists">
          {#each lists as { list, part, name, hint } (list)}
            <section aria-label={name}>
              <h2>{name}</h2>
              <ul>
                {#each shown.rows[list] as { id, text } (id)}
                  <IdeaRow
                    idea={text}
                    onsave={(text) => edit(shown.id, list, part, id, text)}
                    ondelete={() => remove(shown.id, list, id)}
                  />
                {/each}
              </ul>
              <form
                onsubmit={(event) => {
                  event.preventDefault();
                  add(shown.id, list, part);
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

        <div class="bar">
          {#if originals.some(({ id }) => id === shown.id)}
            <button onclick={() => addOriginals(shown.id, shown.name)}>Add back the originals</button>
          {/if}
          {#each deleted as { id, name } (id)}
            <button onclick={() => addOriginals(id, name)}>Add back the pack “{name}”</button>
          {/each}
        </div>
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

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }

  .bar label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }

  select {
    min-width: 10rem;
    max-width: 100%;
    padding: 0.5rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  .question {
    margin-top: 0.5rem;
    padding: 0.75rem 1rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    overflow-wrap: anywhere;
  }

  .question p {
    margin: 0 0 0.75rem;
  }

  .naming {
    max-width: 30rem;
    margin-top: 0.5rem;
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
