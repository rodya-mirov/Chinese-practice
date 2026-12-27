<script module lang="ts">
  /** A word that was clicked. The place tells it from the same word elsewhere. */
  export interface Picked {
    word: string;
    place: string;
  }
</script>

<script lang="ts">
  import { splitText, type Part } from "./api";

  interface Props {
    text: string;
    /** Whether words are underlined and can be clicked. Otherwise this is plain text. */
    study: boolean;
    picked: Picked | undefined;
    onpick: (picked: Picked) => void;
  }

  let { text, study, picked, onpick }: Props = $props();

  const id = $props.id();
  // Until these arrive, or if they don't, the plain text is shown. It has to be there from the
  // start, because the chat scrolls to a new message as soon as it is drawn.
  let parts = $state.raw<Part[]>();

  $effect(() => {
    if (!study) return;
    let current = true;
    splitText(text).then(
      (result) => {
        if (current) parts = result;
      },
      (error) => console.error(error),
    );
    return () => {
      current = false;
      parts = undefined;
    };
  });

  const placeOf = (index: number) => `${id}-${index}`;
  const pick = (word: string, index: number) => onpick({ word, place: placeOf(index) });

  function onkeydown(event: KeyboardEvent, word: string, index: number) {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    pick(word, index);
  }
</script>

{#if parts}
  {#each parts as part, index}
    {#if part.word}
      <!-- Not a real button, because a line can't break inside one, or be kept from breaking
        between one and the punctuation after it. Pressing the mouse leaves the focus in the
        message box. -->
      <span
        class={{ saved: part.saved }}
        role="button"
        tabindex="0"
        aria-pressed={picked?.place === placeOf(index)}
        title={part.saved ? "In your vocabulary" : undefined}
        onclick={() => pick(part.text, index)}
        onkeydown={(event) => onkeydown(event, part.text, index)}
        onmousedown={(event) => event.preventDefault()}>{part.text}</span>
    {:else}
      {part.text}
    {/if}
  {/each}
{:else}
  {text}
{/if}

<style>
  span {
    cursor: pointer;
    border-radius: 0.2em;
    /* Faint and dotted, because nearly every word has one. It stops short of the word's ends, by
      more than the space between dots, to show where the next one begins. */
    --dot: color-mix(in srgb, var(--accent) 60%, transparent);
    background: repeating-linear-gradient(90deg, var(--dot) 0 2px, transparent 2px 4px) center
      bottom / calc(100% - 0.4em) 1.5px no-repeat;
    -webkit-box-decoration-break: clone;
    box-decoration-break: clone;
  }

  /* A line without gaps, for the words that are in the vocabulary. */
  span.saved {
    background-image: linear-gradient(var(--dot), var(--dot));
  }

  span:hover {
    background-color: var(--user);
  }

  span[aria-pressed="true"] {
    background-color: var(--accent);
    color: var(--on-accent);
  }
</style>
