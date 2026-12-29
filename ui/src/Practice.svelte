<script lang="ts">
  import { gradeWord, type Card, type Grade, type OtherWord } from "./api";
  import NewWords from "./NewWords.svelte";
  import Readings from "./Readings.svelte";
  import type { LiveChat, Stories } from "./stories.svelte";

  let { chat, stories, onclose }: { chat: LiveChat; stories: Stories; onclose: () => void } =
    $props();

  const grades: { grade: Grade; name: string }[] = [
    { grade: "again", name: "Again" },
    { grade: "hard", name: "Hard" },
    { grade: "good", name: "Good" },
    { grade: "easy", name: "Easy" },
  ];

  /** Undefined until they have been found. */
  let cards = $state.raw<Card[]>();
  /** Words of the chat that aren't in the vocabulary. */
  let others = $state.raw<OtherWord[]>([]);
  let error = $state("");

  /** How many cards were graded before an interruption. */
  let before = $state(0);
  /** How many of these cards have been graded. */
  let done = $state(0);
  const card = $derived(cards?.[done]);
  const total = $derived(before + (cards?.length ?? 0));
  let answer = $state(false);
  let shownAt = 0;
  let saving = $state(false);
  let gradeError = $state("");

  async function load() {
    error = "";
    try {
      ({ cards, others, done: before } = await stories.startPractice(chat));
      shownAt = performance.now();
    } catch (e) {
      error = String(e);
    }
  }
  load();

  let finishError = $state("");

  async function finish() {
    try {
      await stories.finishPractice(chat);
    } catch (e) {
      finishError = String(e);
    }
  }

  async function choose(grade: Grade) {
    if (!card || !answer || saving) return;
    saving = true;
    try {
      await gradeWord(card.simplified, grade, Math.round(performance.now() - shownAt));
      done += 1;
      answer = false;
      gradeError = "";
      shownAt = performance.now();
    } catch (e) {
      gradeError = String(e);
    } finally {
      saving = false;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    // Holding a key down would otherwise go through one card after another.
    if (event.repeat) {
      if (event.key === "Enter" || event.key === " ") event.preventDefault();
      return;
    }
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const chosen = grades[Number(event.key) - 1];
    if (chosen) choose(chosen.grade);
  }

  // Without scrolling, so that a long answer is seen from its start.
  const focus = (node: HTMLElement) => node.focus({ preventScroll: true });
</script>

<svelte:window {onkeydown} />

<main>
  <header>
    <button onclick={onclose}>← Back to the story</button>
    <h1 lang="zh-Hans">{chat.title}</h1>
    {#if cards && card}
      <span class="progress">{before + done + 1} of {total}</span>
    {/if}
  </header>

  <div class="middle">
    {#if error}
      <div class="error" role="alert">
        <p>Couldn’t find the words to practise: {error}</p>
        <button onclick={load}>Try again</button>
      </div>
    {:else if !cards}
      <p class="muted" role="status">Finding the words to practise…</p>
    {:else if card}
      {#key done}
        <section class="card" aria-label="Flashcard">
          <h2 lang="zh-Hans">{card.simplified}</h2>
          {#if answer}
            <div class="answer" aria-live="polite">
              {#if card.looked_up > 0}
                <p class="looked-up">
                  You looked this up {card.looked_up === 1 ? "once" : `${card.looked_up} times`} during the story.
                </p>
              {/if}
              <Readings entries={card.entries} />
            </div>
            <div class="bottom">
              {#if gradeError}
                <p class="error" role="alert">Couldn’t save the answer: {gradeError}</p>
              {/if}
              <div class="grades" role="group" aria-label="How well did you remember it?">
                {#each grades as { grade, name }, place (grade)}
                  <button
                    aria-disabled={saving}
                    title="{name} ({place + 1})"
                    onclick={() => choose(grade)}
                    {@attach (node) => {
                      if (grade === "good") focus(node);
                    }}>{name}</button>
                {/each}
              </div>
            </div>
          {:else}
            <button class="primary" onclick={() => (answer = true)} {@attach focus}>
              Show pinyin and meaning
            </button>
          {/if}
        </section>
      {/key}
    {:else}
      <!-- Not on "Finish", which would close the chat if Return were pressed once too often. -->
      <div class="end" tabindex="-1" {@attach focus}>
        <div role="status">
          {#if total === 0}
            <p>None of this chat’s words are up for review.</p>
          {:else}
            <p>Done. You practised {total} {total === 1 ? "word" : "words"}.</p>
          {/if}
        </div>
        {#if others.length > 0}
          <NewWords words={others} />
        {/if}
        {#if finishError}
          <p class="error" role="alert">Couldn’t finish: {finishError}</p>
        {/if}
        <button class="primary" onclick={finish}>Finish</button>
      </div>
    {/if}
  </div>
</main>

<style>
  main {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    height: 100dvh;
  }

  header {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  header button {
    flex: none;
  }

  h1 {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-size: 1.125rem;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .progress,
  .muted {
    color: var(--muted);
  }

  .progress {
    flex: none;
  }

  .middle {
    display: grid;
    padding: 1.5rem;
    overflow-y: auto;
  }

  /* Centered by margins, so that a small window can scroll to all of it. */
  .middle > * {
    margin: auto;
  }

  /* The word stays in its place when the answer appears below it. */
  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: min(32rem, 100%);
    min-height: 22rem;
    text-align: center;
    overflow-wrap: anywhere;
  }

  h2 {
    margin: 0 0 1.5rem;
    font-size: clamp(3.5rem, 16cqi, 6rem);
    font-weight: 500;
    line-height: 1.2;
  }

  p {
    margin: 0;
  }

  /* As wide as it needs to be, so that a short one is still in the middle. */
  .answer {
    max-width: 100%;
    margin: -0.5rem 0 0.75rem;
    text-align: left;
    --pinyin-size: 1.5rem;
  }

  /* Above the pinyin and as dark as the word, so that it isn't missed when going through quickly. */
  .looked-up {
    margin-bottom: 0.75rem;
    font-weight: 600;
  }

  /* Some words have a long answer, and the grades stay in reach below it. */
  .bottom {
    position: sticky;
    bottom: -1.5rem;
    width: 100%;
    padding: 0.75rem 0 1.5rem;
    background: var(--bg);
  }

  .grades {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 0.5rem;
    width: 100%;
  }

  .grades button {
    padding-inline: 0.25rem;
  }

  .end {
    outline: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1.5rem;
    width: min(44rem, 100%);
  }

  .error {
    margin-bottom: 0.5rem;
    color: var(--error);
  }

  div.error {
    margin: auto;
    max-width: 34rem;
    overflow-wrap: anywhere;
  }

  div.error p {
    margin-bottom: 0.5rem;
  }
</style>
