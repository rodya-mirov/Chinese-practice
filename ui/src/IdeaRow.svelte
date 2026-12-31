<script lang="ts">
  interface Props {
    idea: string;
    /** Rejects with the reason if it can't be saved. `stay` keeps the focus on the idea. */
    onsave: (text: string, stay: boolean) => Promise<void>;
    ondelete: () => void;
  }

  let { idea, onsave, ondelete }: Props = $props();

  // Each idea has a row of its own, so it never changes under what is being typed.
  // svelte-ignore state_referenced_locally
  let draft = $state(idea);
  let error = $state("");
  let saving = false;

  async function save(stay: boolean) {
    if (saving) return;
    if (draft.trim() === idea) return revert();
    saving = true;
    error = "";
    try {
      await onsave(draft, stay);
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  function revert() {
    draft = idea;
    error = "";
  }

  function onkeydown(event: KeyboardEvent) {
    // An Enter or Escape for the input method. See Chat.svelte about 229.
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Enter") {
      event.preventDefault();
      save(true);
    }
    if (event.key === "Escape") revert();
  }
</script>

<li>
  <div class="row">
    <div class="field" data-text={draft}>
      <textarea
        rows="1"
        aria-label="Edit “{idea}”"
        aria-invalid={error ? "true" : undefined}
        bind:value={draft}
        {onkeydown}
        onblur={() => save(false)}></textarea>
    </div>
    <button aria-label="Delete “{idea}”" title="Delete" onclick={ondelete}>×</button>
  </div>
  {#if error}
    <p role="alert">Not saved: {error}</p>
  {/if}
</li>

<style>
  .row {
    display: flex;
    align-items: flex-start;
    gap: 0.25rem;
  }

  .field {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  /* The same text, unseen behind the box, makes the box as high as a long idea needs. */
  .field::after {
    visibility: hidden;
    /* The space gives an empty idea its line. */
    content: attr(data-text) " ";
  }

  textarea {
    overflow: hidden;
    resize: none;
  }

  .field::after,
  textarea {
    grid-area: 1 / 1;
    /* So that both wrap at the same place. The rule for the whole app leaves out ::after. */
    box-sizing: border-box;
    width: 100%;
    margin: 0;
    padding: 0.25rem 0.5rem;
    border: 1px solid transparent;
    border-radius: 0.375rem;
    background: transparent;
    color: var(--text);
    font: inherit;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  textarea:hover {
    border-color: var(--line);
  }

  textarea:focus {
    background: var(--surface);
  }

  textarea[aria-invalid] {
    border-color: var(--error);
  }

  button {
    height: 2rem;
    padding: 0 0.625rem;
    border-color: transparent;
    background: transparent;
    color: var(--muted);
    font-size: 1.125rem;
    line-height: 1;
  }

  button:hover {
    background: var(--hover);
    color: var(--text);
  }

  p {
    margin: 0 0.5rem 0.25rem;
    color: var(--error);
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }
</style>
