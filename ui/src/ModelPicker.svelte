<script lang="ts">
  import { onMount } from "svelte";
  import { chooseModel, getModels, type Model } from "./api";

  /** Moves the focus to where typing belongs, if there is such a place on this screen. */
  let { focusText }: { focusText?: () => void } = $props();

  let models = $state<Model[]>([]);
  let chosen = $state("");
  let error = $state("");

  // Also run after a failed change, so that the list never shows a model that isn't in use.
  async function load() {
    const result = await getModels();
    models = result.all;
    chosen = result.chosen;
  }

  async function change() {
    error = "";
    focusText?.();
    try {
      await chooseModel(chosen);
    } catch (e) {
      error = String(e);
      await load();
    }
  }

  // Closing the list without a change leaves the focus here, where a letter would pick another
  // model. Moving the focus first sends the letter there instead.
  function onkeydown(event: KeyboardEvent) {
    const types = event.key.length === 1 && event.key !== " ";
    if (types && !event.metaKey && !event.ctrlKey) focusText?.();
  }

  onMount(() => {
    load().catch((e) => (error = String(e)));
  });
</script>

<div>
  <label>
    Model
    <select bind:value={chosen} onchange={change} {onkeydown} disabled={models.length === 0}>
      {#each models as model (model.id)}
        <option value={model.id}>{model.name}</option>
      {/each}
    </select>
  </label>
  {#if error}
    <p role="alert">{error}</p>
  {/if}
</div>

<style>
  /* Kept quiet, because changing the model should be rare. */
  div {
    font-size: 0.8125rem;
    text-align: right;
  }

  label {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 0.25rem;
    color: var(--muted);
  }

  select {
    min-width: 0;
    padding: 0.125rem 0.25rem;
    border: 1px solid transparent;
    border-radius: 0.375rem;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  select:hover {
    border-color: var(--control-line);
    color: var(--text);
  }

  p {
    margin: 0.25rem 0 0;
    color: var(--error);
  }
</style>
