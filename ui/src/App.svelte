<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  const greeting = invoke<string>("greeting");
</script>

<main>
  {#await greeting then text}
    <p lang="zh-Hans">{text}</p>
  {:catch error}
    <p role="alert">{String(error)}</p>
  {/await}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
  }

  main {
    display: grid;
    place-content: center;
    min-height: 100vh;
    font-size: 3rem;
  }
</style>
