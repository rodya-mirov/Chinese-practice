<script lang="ts">
  import { quit } from "./api";
  import ModelPicker from "./ModelPicker.svelte";

  let { onstart, onsettings }: { onstart: () => void; onsettings: () => void } = $props();
</script>

<main>
  <h1>Chinese Practice</h1>
  <button class="primary" onclick={onstart}>Get story</button>
  <button onclick={onsettings}>Settings</button>
  <button onclick={() => quit()}>Quit</button>
  <div class="model"><ModelPicker /></div>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.75rem;
    min-height: 100dvh;
    padding: 2rem;
  }

  h1 {
    margin: 0 0 1.5rem;
    font-size: 2rem;
    font-weight: 600;
  }

  button {
    width: 12rem;
  }

  .model {
    position: fixed;
    right: 1rem;
    bottom: 0.5rem;
  }
</style>
