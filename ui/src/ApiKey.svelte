<script lang="ts">
  import { onMount } from "svelte";
  import { hasApiKey, removeApiKey, saveApiKey } from "./api";

  let { onback }: { onback: () => void } = $props();

  let saved = $state<boolean>();
  let draft = $state("");
  let busy = $state(false);
  let error = $state("");
  let done = $state("");

  // The action returns whether a key is saved afterwards. Saving and removing already know, and
  // checking again could make macOS ask for permission a second time.
  async function run(action: () => Promise<boolean>, message = "") {
    if (busy) return;
    busy = true;
    error = done = "";
    try {
      saved = await action();
      done = message;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const save = () =>
    run(async () => {
      await saveApiKey(draft);
      draft = "";
      return true;
    }, "Key saved.");

  const remove = () =>
    run(async () => {
      await removeApiKey();
      return false;
    }, "Key removed.");

  onMount(() => {
    run(hasApiKey);
  });
</script>

<main>
  <header>
    <button onclick={onback}>← Back</button>
  </header>

  <div class="column">
    <h1>API key</h1>
    <p>
      Stories and replies come from an AI model through OpenRouter. Create a key at
      <strong>openrouter.ai/keys</strong>, give it a spending limit, and paste it here. It is kept
      in the macOS Keychain.
    </p>

    <p class="state">
      {#if saved === undefined}
        {error ? "" : "Checking for a saved key…"}
      {:else if saved}
        A key is saved. To replace it, enter a new one.
      {:else}
        No key is saved yet.
      {/if}
    </p>

    <form
      onsubmit={(event) => {
        event.preventDefault();
        save();
      }}
    >
      <label for="key">OpenRouter API key</label>
      <input
        id="key"
        type="password"
        bind:value={draft}
        autocomplete="off"
        spellcheck="false"
        placeholder="sk-or-…"
      />
      <div class="actions">
        <button class="primary" disabled={busy || draft.trim() === ""}>
          {saved ? "Replace key" : "Save key"}
        </button>
        <!-- Also offered when the check failed, so that a bad entry can be cleared. -->
        {#if saved || (saved === undefined && error)}
          <button type="button" disabled={busy} onclick={remove}>Remove key</button>
        {/if}
      </div>
    </form>

    <p role="status">{done}</p>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
  </div>
</main>

<style>
  header {
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .column {
    max-width: 34rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  .state {
    color: var(--muted);
  }

  label {
    display: block;
    margin-bottom: 0.25rem;
  }

  input {
    width: 100%;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  .actions {
    display: flex;
    gap: 0.75rem;
    margin-top: 0.75rem;
  }

  .error {
    color: var(--error);
    overflow-wrap: anywhere;
  }
</style>
