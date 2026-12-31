<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    getIdeaExample,
    getIdeas,
    restoreIdeas,
    saveIdeas,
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

  let ideas = $state.raw<Ideas>();
  let loadError = $state("");
  let error = $state("");
  let example = $state("");
  /** What was done last, and the ideas before it if it can be undone. */
  let done = $state.raw<{ message: string; before?: Ideas }>();
  let added = $state<Record<List, string>>({ people: "", places: "", situations: "" });
  let addErrors = $state<Record<List, string>>({ people: "", places: "", situations: "" });

  let root: HTMLElement;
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

  async function load() {
    try {
      ideas = await getIdeas();
      loadError = "";
      await showExample();
    } catch (e) {
      loadError = String(e);
    }
  }

  const add = (list: List, part: keyof GivenIdeas) =>
    inTurn(async () => {
      const idea = added[list];
      addErrors[list] = "";
      try {
        ideas = await saveIdeas({ ...ideas!, [list]: [...ideas![list], idea] });
      } catch (e) {
        addErrors[list] = String(e);
        return;
      }
      added[list] = "";
      done = undefined;
      showExample({ [part]: idea });
    });

  const edit = (list: List, part: keyof GivenIdeas, old: string, idea: string, stay: boolean) =>
    inTurn(async () => {
      const place = ideas![list].indexOf(old);
      if (place < 0) return;
      const changed = ideas![list].map((other) => (other === old ? idea : other));
      ideas = await saveIdeas({ ...ideas!, [list]: changed });
      done = undefined;
      showExample({ [part]: idea });
      if (!stay) return;
      // Its row was replaced by one for the new text.
      await tick();
      const rows = root.querySelectorAll<HTMLElement>(`[data-list=${list}] li textarea`);
      rows[place]?.focus();
    });

  /** Runs something that can be undone, or that can only fail for the page as a whole. */
  const change = (action: () => Promise<{ message: string; before?: Ideas }>) =>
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

  const remove = (list: List, idea: string) =>
    change(async () => {
      const before = ideas!;
      ideas = await saveIdeas({ ...before, [list]: before[list].filter((other) => other !== idea) });
      return { message: `Deleted “${idea}”.`, before };
    });

  const undo = (before: Ideas) =>
    change(async () => {
      ideas = await saveIdeas(before);
      return { message: "Undone." };
    });

  const count = (ideas: Ideas) => lists.reduce((sum, { list }) => sum + ideas[list].length, 0);

  const restore = () =>
    change(async () => {
      const before = ideas;
      ideas = await restoreIdeas();
      loadError = "";
      if (!before) return { message: "These are the originals." };
      const more = count(ideas) - count(before);
      if (more === 0) return { message: "None of the originals were missing." };
      return { message: `Added ${more} ${more === 1 ? "idea" : "ideas"} back.`, before };
    });

  onMount(() => {
    load();
  });
</script>

<main bind:this={root}>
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
        <button onclick={restore}>Start over with the originals</button>
        <p class="muted">Starting over keeps the old file under another name.</p>
      {:else if ideas}
        <section class="example" aria-label="Example">
          <p>{example}</p>
          <button onclick={() => showExample()}>Another example</button>
        </section>

        <div class="lists">
          {#each lists as { list, part, name, hint } (list)}
            <section aria-label={name} data-list={list}>
              <h2>{name}</h2>
              <ul>
                {#each ideas[list] as idea (idea)}
                  <IdeaRow
                    {idea}
                    onsave={(text, stay) => edit(list, part, idea, text, stay)}
                    ondelete={() => remove(list, idea)}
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

        <button onclick={restore}>Add back the originals</button>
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
