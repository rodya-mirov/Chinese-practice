<script lang="ts">
  import { onMount, tick } from "svelte";
  import { backUp, getBackups, restoreBackup, type Backup } from "./api";

  let { onback }: { onback: () => void } = $props();

  let found = $state.raw<{ words: number | null; backups: Backup[] }>();
  /** The name of the backup that may be restored, once that is confirmed. */
  let asking = $state<string>();
  let busy = $state(false);
  let error = $state("");
  let done = $state("");
  let question = $state<HTMLElement>();

  async function run(action?: () => Promise<unknown>, message = "") {
    if (busy) return;
    busy = true;
    error = done = "";
    try {
      await action?.();
      asking = undefined;
      done = message;
    } catch (e) {
      error = String(e);
    }
    try {
      found = await getBackups();
    } catch (e) {
      error ||= String(e);
    }
    busy = false;
  }

  const restore = ({ name, at }: Backup) =>
    run(() => restoreBackup(name), `Your vocabulary is as it was on ${time(at)}.`);

  async function ask({ name }: Backup) {
    asking = name;
    await tick();
    question?.focus();
  }

  const count = (n: number) => `${n.toLocaleString("en-US")} ${n === 1 ? "word" : "words"}`;

  // With seconds, to tell apart a backup and a restore soon after it.
  const time = (at: string) =>
    new Date(at).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "medium" });

  const reasons = {
    asked: "",
    before_restore: "Before another was restored",
    before_list: "Before a word list was added",
    before_update: "Before an update of the app",
  };

  const details = ({ words, reason }: Backup) =>
    [words === null ? "Can’t be read" : count(words), reasons[reason]].filter(Boolean).join(" · ");

  onMount(() => {
    run();
  });
</script>

<main>
  <header>
    <button onclick={onback}>← Back</button>
  </header>

  <div class="column">
    <h1>Backups</h1>
    <p>
      A backup keeps your vocabulary as it is now: the words, every review, and which words are
      ignored. Restoring it goes back to that. Stories and spending aren’t part of it.
    </p>
    <button class="primary" disabled={busy} onclick={() => run(backUp, "Backed up.")}>
      Back up now
    </button>
    <p role="status">{done}</p>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    {#if found}
      {#if found.words === null}
        <p class="error">Your vocabulary can’t be read now. Restoring a backup may help.</p>
      {:else}
        <p class="muted">Your vocabulary has {count(found.words)} now.</p>
      {/if}
      {#if found.backups.length === 0}
        <p class="muted">There are no backups yet.</p>
      {:else}
        <ul aria-label="Backups">
          {#each found.backups as backup (backup.name)}
            <li>
              <div class="row">
                <div>
                  {time(backup.at)}
                  <div class="muted">
                    {details(backup)}
                  </div>
                </div>
                {#if backup.words !== null && asking !== backup.name}
                  <button
                    disabled={busy}
                    aria-label="Restore {time(backup.at)}"
                    onclick={() => ask(backup)}>Restore…</button>
                {/if}
              </div>
              {#if backup.words !== null && asking === backup.name}
                <div
                  class="question"
                  role="group"
                  aria-label="Restore this backup?"
                  tabindex="-1"
                  bind:this={question}
                >
                  <p>
                    Go back to {count(backup.words)}{found.words === null
                      ? ""
                      : `, from ${count(found.words)} now`}? Words added and
                    reviews done since {time(backup.at)} will be gone. {found.words === null
                      ? "What is there now is copied first, but the copy may be damaged too."
                      : "Your vocabulary as it is now is backed up first, so you can return to it."}
                  </p>
                  <div class="actions">
                    <button class="primary" disabled={busy} onclick={() => restore(backup)}>
                      Restore {count(backup.words)}
                    </button>
                    <button disabled={busy} onclick={() => (asking = undefined)}>Cancel</button>
                  </div>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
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

  .muted {
    color: var(--muted);
  }

  .error {
    color: var(--error);
    overflow-wrap: anywhere;
  }

  ul {
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--line);
    list-style: none;
  }

  li {
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--line);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  .row .muted {
    font-size: 0.875rem;
  }

  .question {
    margin-top: 0.5rem;
    padding: 0.75rem 1rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
  }

  .question p {
    margin: 0;
  }

  .actions {
    display: flex;
    gap: 0.75rem;
    margin-top: 0.75rem;
  }
</style>
