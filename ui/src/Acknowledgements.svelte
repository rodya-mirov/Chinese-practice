<script lang="ts">
  import { onMount } from "svelte";
  import { getCredits, openLink, type Credits } from "./api";

  let { onback }: { onback: () => void } = $props();

  let credits = $state<Credits>();
  let error = $state("");

  async function open(url: string) {
    error = "";
    try {
      await openLink(url);
    } catch (e) {
      error = String(e);
    }
  }

  onMount(async () => {
    try {
      credits = await getCredits();
    } catch (e) {
      error = String(e);
    }
  });
</script>

<!-- Not a real link, because the window would follow one itself when it is opened from the menu
     that a right click brings up. -->
{#snippet link(text: string, url: string)}
  <button class="link" role="link" title={url} onclick={() => open(url)}>{text}</button>
{/snippet}

<main>
  <header>
    <button onclick={onback}>← Back</button>
  </header>

  <div class="column">
    <h1>Acknowledgements</h1>
    <p>This app relies on free data and software that other people made.</p>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    {#if credits}
      <h2>Understanding Chinese text</h2>
      {#each credits.language as credit (credit.name)}
        <section>
          <h3>{@render link(credit.name, credit.url)}</h3>
          <p>{credit.used_for}</p>
          <p>
            License:
            {#if credit.license_url}
              {@render link(credit.license, credit.license_url)}
            {:else}
              {credit.license}
            {/if}
          </p>
          {#if credit.notice}
            <details>
              <summary>License text</summary>
              <pre>{credit.notice}</pre>
            </details>
          {/if}
        </section>
      {/each}

      <h2>Libraries</h2>
      <table>
        <thead>
          <tr><th>Name</th><th>Used for</th><th>License</th></tr>
        </thead>
        <tbody>
          {#each credits.libraries as credit (credit.name)}
            <tr>
              <td>{@render link(credit.name, credit.url)}</td>
              <td>{credit.used_for}</td>
              <td>{credit.license}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</main>

<style>
  header {
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .column {
    max-width: 38rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  h2 {
    margin: 2rem 0 0.75rem;
    font-size: 1.1rem;
    font-weight: 600;
  }

  h3 {
    margin: 0;
    font-size: 1rem;
    font-weight: 600;
  }

  section {
    padding: 0.75rem 0;
    border-top: 1px solid var(--line);
  }

  section p {
    margin: 0.25rem 0;
  }

  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    text-align: left;
    text-decoration: underline;
  }

  summary {
    cursor: pointer;
  }

  pre {
    margin: 0.5rem 0 0;
    padding: 0.75rem;
    border: 1px solid var(--line);
    border-radius: 0.375rem;
    background: var(--surface);
    font-size: 0.8rem;
    white-space: pre-wrap;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 0.35rem 0.75rem 0.35rem 0;
    border-top: 1px solid var(--line);
    text-align: left;
    vertical-align: top;
  }

  .error {
    color: var(--error);
    overflow-wrap: anywhere;
  }
</style>
