<script lang="ts">
  import { onMount } from "svelte";
  import { getOrigin, type Origin } from "./api";
  import type { LiveChat } from "./stories.svelte";

  let { chat, onback }: { chat: LiveChat; onback: () => void } = $props();

  let origin = $state.raw<Origin>();
  let error = $state("");
  let back: HTMLElement;

  const time = (at: string) =>
    new Date(at).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" });

  onMount(async () => {
    back.focus();
    try {
      origin = await getOrigin(chat.id);
    } catch (e) {
      error = String(e);
    }
  });
</script>

{#snippet told(name: string, text: string)}
  <h3>{name}</h3>
  <pre lang="zh-Hans">{text}</pre>
{/snippet}

<main>
  <header>
    <button bind:this={back} onclick={onback}>← Back to the story</button>
  </header>

  <div class="scroller">
    <div class="column">
      <h1>How <span lang="zh-Hans">{chat.title}</span> was made</h1>
      {#if error}
        <p class="error" role="alert">{error}</p>
      {/if}
      {#if origin}
        <dl>
          {#if origin.premise}
            <dt>Who</dt>
            <dd>{origin.premise.person}</dd>
            <dt>Where</dt>
            <dd>{origin.premise.place}</dd>
            <dt>What happens</dt>
            <dd>{origin.premise.situation}</dd>
            {#if origin.premise.pack}
              <dt>Drawn from</dt>
              <dd>{origin.premise.pack}</dd>
            {/if}
          {/if}
          {#if origin.custom_premise}
            <dt>Custom prompt</dt>
            <dd class="custom">{origin.custom_premise}</dd>
          {/if}
          <dt>Review words</dt>
          <dd lang={origin.words.length ? "zh-Hans" : undefined}>{origin.words.join("、") || "None"}</dd>
          {#if origin.construction}
            <dt>Construction</dt>
            <dd lang="zh-Hans">{origin.construction.pattern}</dd>
            <dt>Used in</dt>
            {#if origin.construction.sentence}
              <dd lang="zh-Hans">{origin.construction.sentence}</dd>
            {:else}
              <dd>Not found in the story</dd>
            {/if}
          {/if}
          <dt>Dialect</dt>
          <dd>{origin.dialect}</dd>
          <dt>Vocabulary</dt>
          <dd>{origin.vocabulary}</dd>
          <dt>Grammar</dt>
          <dd>{origin.grammar}</dd>
          <dt>Written by</dt>
          <dd>{origin.model}</dd>
          <dt>Written on</dt>
          <dd>{time(origin.at)}</dd>
        </dl>

        {#if origin.prompt}
          <h2>What the model was told</h2>
          {@render told("Instructions", origin.prompt.system)}
          {@render told("Request", origin.prompt.request)}
          {@render told("Note on the title", origin.prompt.title_description)}
          {@render told("Note on the text", origin.prompt.text_description)}
          {#if origin.prompt.construction_description}
            {@render told("Note on the construction", origin.prompt.construction_description)}
          {/if}
        {:else}
          <p class="muted">
            This story is from before the app kept what a story should be about and what the model
            was told.
          </p>
        {/if}
      {/if}
    </div>
  </div>
</main>

<style>
  main {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100dvh;
  }

  header {
    padding: 0.625rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .scroller {
    overflow-y: auto;
  }

  .column {
    max-width: 44rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
    overflow-wrap: anywhere;
  }

  h1 {
    margin: 0 0 1rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  h1 span {
    font-size: inherit;
  }

  h2 {
    margin: 1.5rem 0 0;
    font-size: 1.1rem;
    font-weight: 600;
  }

  h3 {
    margin: 1rem 0 0.25rem;
    color: var(--muted);
    font-size: 0.9375rem;
    font-weight: 400;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: baseline;
    gap: 0.25rem 1.25rem;
    margin: 0;
  }

  dt,
  .muted {
    color: var(--muted);
  }

  dd {
    margin: 0;
  }

  .custom {
    white-space: pre-wrap;
  }

  pre {
    margin: 0;
    padding: 0.75rem 1rem;
    border: 1px solid var(--line);
    border-radius: 0.375rem;
    background: var(--surface);
    /* Mostly English, unlike other text that is marked as Chinese. */
    font-family: system-ui, "PingFang SC", sans-serif;
    font-size: 0.9375rem;
    line-height: 1.6;
    white-space: pre-wrap;
  }

  .error {
    color: var(--error);
  }
</style>
