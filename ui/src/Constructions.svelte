<script lang="ts">
  import { onMount } from "svelte";
  import { chooseConstructions, getConstructions, type Construction } from "./api";

  let { onback }: { onback: () => void } = $props();

  let all = $state.raw<(Construction & { chosen: boolean })[]>();
  let error = $state("");
  let changeError = $state("");

  const chosen = $derived(all?.filter((construction) => construction.chosen).length ?? 0);

  async function load() {
    try {
      all = await getConstructions();
      error = "";
    } catch (e) {
      error = String(e);
    }
  }
  onMount(() => {
    load();
  });

  const set = (ids: string[], chosen: boolean) =>
    (all = all?.map((one) => (ids.includes(one.id) ? { ...one, chosen } : one)));

  /** One after the other, so that the last click is also what is saved last. */
  let saving: Promise<unknown> = Promise.resolve();

  function choose(ids: string[], chosen: boolean) {
    // At once, so that a slow answer doesn't get in the way of the next click.
    set(ids, chosen);
    changeError = "";
    saving = saving.then(async () => {
      try {
        await chooseConstructions(ids, chosen);
      } catch (e) {
        changeError = String(e);
        await load();
      }
    });
  }

  function chooseAll(chosen: boolean) {
    const changed = all?.filter((construction) => construction.chosen !== chosen) ?? [];
    choose(changed.map(({ id }) => id), chosen);
  }
</script>

<main>
  <header>
    <button onclick={onback}>← Back</button>
    <h1>Constructions</h1>
  </header>

  <div class="scroller">
    <div class="column">
      <p>
        Grammar that belongs to particular words. Choose the ones you want to practise.
      </p>
      {#if error}
        <div class="error" role="alert">
          <p>{error}</p>
          <button onclick={load}>Try again</button>
        </div>
      {/if}
      {#if all}
        <div class="all">
          <label>
            <input
              type="checkbox"
              checked={chosen === all.length}
              indeterminate={chosen > 0 && chosen < all.length}
              onchange={(event) => chooseAll(event.currentTarget.checked)}
            />
            Practise all
          </label>
          <span class="muted" role="status">{chosen} of {all.length} chosen</span>
        </div>
        {#if changeError}
          <p class="error" role="alert">Couldn’t save the choice: {changeError}</p>
        {/if}

        <ul aria-label="Constructions">
          {#each all as construction (construction.id)}
            <li>
              <label>
                <input
                  type="checkbox"
                  aria-label="Practise {construction.pattern}"
                  checked={construction.chosen}
                  onchange={(event) => choose([construction.id], event.currentTarget.checked)}
                />
                <span class="pattern" lang="zh-Hans">{construction.pattern}</span>
              </label>
              <div class="about">
                <p class="pinyin" lang="zh-Latn-pinyin">{construction.pinyin}</p>
                <p>{construction.meaning}</p>
                <p class="muted">{construction.note}</p>
                <p class="example" lang="zh-Hans">{construction.example}</p>
                <p class="muted">{construction.translation}</p>
              </div>
            </li>
          {/each}
        </ul>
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
    gap: 1rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 600;
  }

  .scroller {
    overflow-y: auto;
  }

  .column {
    max-width: 48rem;
    margin: 0 auto;
    padding: 1rem;
    overflow-wrap: anywhere;
  }

  p {
    margin: 0;
  }

  .all {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1rem;
    padding: 0.75rem 0;
  }

  .muted {
    color: var(--muted);
  }

  label {
    display: flex;
    align-items: baseline;
    gap: 0.75rem;
  }

  input {
    flex: none;
    width: 1rem;
    height: 1rem;
    margin: 0;
    accent-color: var(--accent);
  }

  ul {
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--line);
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 15rem minmax(0, 1fr);
    align-items: baseline;
    gap: 0.25rem 1rem;
    padding: 0.75rem 0;
    border-bottom: 1px solid var(--line);
  }

  .pattern {
    font-size: 1.35rem;
  }

  .pinyin {
    color: var(--accent);
    font-weight: 600;
  }

  .example {
    margin-top: 0.375rem;
  }

  .error {
    color: var(--error);
  }

  @media (max-width: 40rem) {
    li {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
