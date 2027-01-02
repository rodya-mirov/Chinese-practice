<script lang="ts">
  import Constructions from "./Constructions.svelte";
  import Words from "./Words.svelte";

  let { onback, onlists }: { onback: () => void; onlists: () => void } = $props();

  const tabs = [
    { id: "words", name: "Words" },
    { id: "constructions", name: "Constructions" },
  ] as const;

  let tab = $state<(typeof tabs)[number]["id"]>("words");
  // Read when they are first needed. From then on they keep their search and their place.
  let opened = $state(false);
</script>

<main>
  <header>
    <button onclick={onback}>← Back</button>
    <h1>Vocabulary</h1>
    <fieldset aria-label="Show">
      {#each tabs as { id, name } (id)}
        <label>
          <input
            type="radio"
            name="tab"
            value={id}
            checked={tab === id}
            onchange={() => {
              tab = id;
              opened ||= id === "constructions";
            }}
          />
          {name}
        </label>
      {/each}
    </fieldset>
    {#if tab === "words"}
      <button class="lists" onclick={onlists}>Add a word list…</button>
    {/if}
  </header>

  <!-- Invisible instead of gone, because a list that isn't laid out forgets how far it was scrolled. -->
  <div class="tab" style:visibility={tab === "words" ? "visible" : "hidden"}>
    <Words active={tab === "words"} />
  </div>
  {#if opened}
    <div class="tab" style:visibility={tab === "constructions" ? "visible" : "hidden"}>
      <Constructions active={tab === "constructions"} />
    </div>
  {/if}
</main>

<style>
  main {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
    height: 100dvh;
  }

  header {
    display: flex;
    align-items: center;
    gap: 1rem;
    /* As high as it is with the button for the lists. */
    min-height: 3.75rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 600;
  }

  fieldset {
    display: flex;
    margin: 0;
    padding: 0;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    overflow: hidden;
  }

  label {
    position: relative;
    padding: 0.35rem 0.9rem;
    background: var(--surface);
    cursor: pointer;
  }

  label:has(:checked) {
    background: var(--accent);
    color: var(--on-accent);
  }

  label:has(:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: -4px;
  }

  label:has(:checked:focus-visible) {
    outline-color: var(--on-accent);
  }

  label input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  .lists {
    margin-left: auto;
  }

  .tab {
    grid-area: 2 / 1;
    min-height: 0;
  }
</style>
