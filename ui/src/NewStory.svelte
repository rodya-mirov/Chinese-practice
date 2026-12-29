<script lang="ts">
  import { onMount } from "svelte";
  import { getUpForReview } from "./api";
  import ModelPicker from "./ModelPicker.svelte";
  import type { Stories } from "./stories.svelte";

  let { stories }: { stories: Stories } = $props();

  let up = $state.raw<{ due: number; new: number }>();
  let upError = $state("");

  async function count() {
    try {
      up = await getUpForReview();
      upError = "";
    } catch (error) {
      upError = String(error);
    }
  }

  onMount(() => {
    count();
    // Words come due while the screen is open, and a new day starts.
    const timer = setInterval(count, 60_000);
    return () => clearInterval(timer);
  });
</script>

<svelte:window onfocus={count} />

<main>
  <div class="middle">
    {#if stories.writing}
      <p class="status" role="status">Writing a story…</p>
    {:else}
      <form
        onsubmit={(event) => {
          event.preventDefault();
          stories.write();
        }}
      >
        <div>
          <h1>New story</h1>
          {#if upError}
            <p class="error" role="alert">Couldn’t count the words up for review: {upError}</p>
          {:else if up}
            <p class="up">
              Up for review: {up.due.toLocaleString("en-US")} due, {up.new.toLocaleString("en-US")} new
            </p>
          {/if}
        </div>

        {#if stories.storyError}
          <p class="error" role="alert">Couldn’t get a story: {stories.storyError}</p>
        {/if}

        <fieldset>
          <legend>Dialect</legend>
          {#each stories.dialects as { id, name } (id)}
            <label>
              <input
                type="radio"
                name="dialect"
                value={id}
                checked={stories.options?.dialect === id}
                onchange={() => stories.choose({ dialect: id })}
              />
              {name}
            </label>
          {/each}
        </fieldset>
        {#if stories.options}
          <label class="number">
            Review words
            <select
              value={stories.options.review_words}
              onchange={(event) => stories.choose({ review_words: Number(event.currentTarget.value) })}
            >
              {#each { length: stories.mostReviewWords + 1 }, count}
                <option value={count}>{count}</option>
              {/each}
            </select>
          </label>
        {/if}
        {#if stories.optionsError}
          <p class="error" role="alert">
            This choice won’t be remembered: {stories.optionsError}
          </p>
        {/if}

        <button class="primary" disabled={!stories.options}>Write story</button>
      </form>
    {/if}
  </div>
  <footer><ModelPicker /></footer>
</main>

<style>
  main {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    height: 100dvh;
  }

  .middle {
    /* Holds the hidden radio buttons, which could otherwise make the page itself scroll. */
    position: relative;
    display: grid;
    padding: 2rem;
    overflow-y: auto;
  }

  /* Centered by margins, so that a small window can scroll to all of it. */
  form,
  .status {
    margin: auto;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    width: min(24rem, 100%);
  }

  h1 {
    margin: 0;
    font-size: 2rem;
    font-weight: 600;
    text-align: center;
  }

  .up {
    margin: 0.25rem 0 0;
    color: var(--muted);
    text-align: center;
  }

  fieldset {
    display: flex;
    gap: 0.5rem;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: none;
  }

  legend {
    padding: 0 0 0.375rem;
    color: var(--muted);
    font-size: 0.9375rem;
  }

  .number {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--muted);
    font-size: 0.9375rem;
  }

  select {
    font: inherit;
    padding: 0.375rem 0.5rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
  }

  fieldset label {
    display: grid;
    flex: 1;
    place-items: center;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    text-align: center;
    cursor: pointer;
  }

  fieldset label:has(:checked) {
    border-color: var(--accent);
    background: var(--user);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  fieldset label:has(:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  /* The label shows the choice and the focus. */
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }

  .status {
    color: var(--muted);
  }

  .error {
    margin: 0;
    color: var(--error);
    overflow-wrap: anywhere;
  }

  footer {
    justify-self: end;
    padding: 0 1rem 0.5rem;
  }
</style>
