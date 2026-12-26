<script lang="ts">
  import { onMount } from "svelte";
  import { chooseModel, getModels, type Model } from "./api";

  let { onchosen }: { onchosen?: () => void } = $props();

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
    onchosen?.();
    try {
      await chooseModel(chosen);
    } catch (e) {
      error = String(e);
      await load();
    }
  }

  onMount(() => {
    load().catch((e) => (error = String(e)));
  });
</script>

<div>
  <label>
    Model
    <select bind:value={chosen} onchange={change} disabled={models.length === 0}>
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
  label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    color: var(--muted);
  }

  select {
    min-width: 0;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  p {
    margin: 0.25rem 0 0;
    color: var(--error);
  }
</style>
