<script lang="ts">
  import LanguageData from "./LanguageData.svelte";

  let {
    onback,
    onideas,
    onkey,
    onspending,
    onbackups,
    oncredits,
  }: {
    onback: () => void;
    onideas: () => void;
    onkey: () => void;
    onspending: () => void;
    onbackups: () => void;
    oncredits: () => void;
  } = $props();
</script>

<main>
  <header>
    <button onclick={onback}>← Back</button>
  </header>

  <div class="column">
    <h1>Settings</h1>
    <button onclick={onideas}>Story ideas</button>
    <button onclick={onkey}>API key</button>
    <button onclick={onspending}>Spending</button>
    <button onclick={onbackups}>Backups</button>
    <button onclick={oncredits}>Acknowledgements</button>
    <LanguageData />
  </div>
</main>

<style>
  header {
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .column {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.75rem;
    max-width: 34rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  .column > button {
    width: 12rem;
  }
</style>
