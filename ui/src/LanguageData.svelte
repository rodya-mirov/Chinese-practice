<script lang="ts">
  import { onMount } from "svelte";
  import { downloadLanguageData, getLanguageData, type LanguageData } from "./api";

  let data = $state<LanguageData>();
  let error = $state("");

  async function run(action: () => Promise<LanguageData>) {
    error = "";
    try {
      data = await action();
    } catch (e) {
      error = String(e);
    }
  }

  function download() {
    data = { state: "downloading" };
    return run(downloadLanguageData);
  }

  onMount(async () => {
    await run(getLanguageData);
    // Joins the download that is already running, to hear how it ends.
    if (data?.state === "downloading") await download();
  });
</script>

<section>
  <h2>Language data</h2>
  <p>
    The dictionary and word lists for reading aids. They are downloaded once, the first time the app
    starts.
  </p>
  <p role="status">
    {#if data?.state === "ready"}
      Downloaded.
    {:else if data?.state === "downloading"}
      Downloading…
    {:else if data?.state === "missing"}
      Not downloaded yet.
    {/if}
  </p>
  {#if data?.state === "failed" || error}
    <p class="error" role="alert">{data?.state === "failed" ? data.message : error}</p>
  {/if}
  {#if data?.state === "failed" || data?.state === "missing"}
    <button onclick={download}>{data.state === "failed" ? "Try again" : "Download"}</button>
  {/if}
</section>

<style>
  section {
    margin-top: 1rem;
    padding-top: 1.25rem;
    border-top: 1px solid var(--line);
  }

  h2 {
    margin: 0 0 0.25rem;
    font-size: 1.1rem;
    font-weight: 600;
  }

  p {
    margin: 0 0 0.5rem;
    color: var(--muted);
  }

  .error {
    color: var(--error);
    overflow-wrap: anywhere;
  }
</style>
