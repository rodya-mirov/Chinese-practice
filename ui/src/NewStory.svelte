<script lang="ts">
  import { onMount } from "svelte";
  import { getUpForReview, type Level } from "./api";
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

  let middle = $state<HTMLElement>();
  let text = $state<HTMLElement>();
  /** Once it is there. */
  function showText(focus: boolean) {
    setTimeout(() => {
      if (focus) text?.focus();
      // The box and the button below it can be out of sight.
      if (middle) middle.scrollTop = middle.scrollHeight;
    });
  }

  const summary = (levels: Level[], chosen?: string) => levels.find(({ id }) => id === chosen)?.summary;

  onMount(() => {
    stories.loadOptions();
    count();
    // Words come due while the screen is open, and a new day starts.
    const timer = setInterval(count, 60_000);
    return () => clearInterval(timer);
  });
</script>

<svelte:window onfocus={count} />

{#snippet difficulty(kind: "vocabulary" | "grammar", name: string)}
  <fieldset class="levels">
    <legend>{name}</legend>
    {#each stories[kind] as level (level.id)}
      <label title={level.summary}>
        <input
          type="radio"
          name={kind}
          value={level.id}
          checked={stories.options?.[kind] === level.id}
          onchange={() => stories.choose({ [kind]: level.id })}
        />
        {level.name}
      </label>
    {/each}
  </fieldset>
{/snippet}

<main>
  <div class="middle" bind:this={middle}>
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
        {@render difficulty("vocabulary", "Vocabulary")}
        {@render difficulty("grammar", "Grammar")}
        {#if stories.options}
          <p class="summary" aria-live="polite">
            <span>{summary(stories.vocabulary, stories.options.vocabulary)}</span>
            <span>{summary(stories.grammar, stories.options.grammar)}</span>
            Review words can be harder. Models don’t always keep to this, so results will vary.
          </p>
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
        <fieldset class="packs">
          <legend>Story ideas</legend>
          {#each stories.packs as { id, name, usable } (id)}
            <label
              class={{ unusable: !usable }}
              title={usable ? undefined : "Needs an idea in each list. See Settings, then Story ideas."}
            >
              <input
                type="radio"
                name="pack"
                value={id}
                disabled={!usable}
                checked={!stories.custom && stories.options?.pack === id}
                onchange={() => {
                  stories.custom = false;
                  stories.choose({ pack: id });
                }}
              />
              {name}
            </label>
          {/each}
          <!-- After a click the user can type at once, but the arrow keys have to be able to go on.
               Those also click the button, with a detail of 0. In WebKit, so does a click on the
               label, so only the label's own click tells them apart. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <label onclick={(event) => event.detail > 0 && showText(true)}>
            <input
              type="radio"
              name="pack"
              value="custom prompt"
              checked={stories.custom}
              onchange={() => {
                stories.custom = true;
                showText(false);
              }}
            />
            Custom
          </label>
        </fieldset>
        {#if stories.custom}
          <label class="custom">
            What should it be about?
            <textarea
              bind:this={text}
              bind:value={stories.customText}
              rows="3"
              placeholder="Two sisters open a bakery, but neither of them can bake."
            ></textarea>
          </label>
        {/if}
        {#if stories.optionsError}
          <p class="error" role="alert">
            This choice won’t be remembered: {stories.optionsError}
          </p>
        {/if}

        <button class="primary" disabled={!stories.canWrite}>Write story</button>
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
    width: min(36rem, 100%);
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
    flex-wrap: wrap;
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

  .summary {
    margin: 0;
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

  .custom {
    display: grid;
    gap: 0.375rem;
    color: var(--muted);
    font-size: 0.9375rem;
  }

  textarea {
    box-sizing: border-box;
    width: 100%;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 1rem;
    resize: vertical;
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

  /* As wide as their names need, so that each stays on one line. */
  .levels label {
    flex: auto;
    white-space: nowrap;
  }

  /* The user names these, so one can be too long for a line. */
  .packs label {
    flex: auto;
    max-width: 100%;
    overflow-wrap: anywhere;
  }

  .unusable {
    border-color: var(--line);
    background: transparent;
    color: var(--muted);
    cursor: default;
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
