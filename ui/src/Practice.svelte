<script lang="ts">
  import {
    addWord,
    getNewWords,
    gradeCard,
    undoGrade,
    type Card,
    type CardId,
    type Construction,
    type Drill,
    type Grade,
    type OtherWord,
  } from "./api";
  import AboutConstruction from "./AboutConstruction.svelte";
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

  /** Words of the chat that aren't in the vocabulary. They are offered before the cards. */
  let others = $state.raw<OtherWord[]>([]);
  /** The words, by themselves. Undefined until the drill starts. */
  let cards = $state.raw<Map<string, Card>>();
  let construction = $state.raw<Construction | null>(null);
  let drill = $state.raw<Drill>({ left: [], done: 0, halfway: 0, outcomes: null });
  let loading = $state(false);
  let error = $state("");

  const next = $derived<CardId | undefined>(drill.left[0]);
  /** The card shown, if it is a word. */
  const word = $derived(next && "word" in next ? cards?.get(next.word) : undefined);
  const pattern = $derived(
    next && "construction" in next && next.construction === construction?.id ? construction : null,
  );
  const same = (a: CardId | undefined, b: CardId) => JSON.stringify(a) === JSON.stringify(b);
  const total = $derived(drill.done + drill.left.length);
  /** Counts the cards shown, because the same one can come twice in a row. */
  let turn = $state(0);
  let answer = $state(false);
  let shownAt = 0;
  /** How long the user thought before a grade that was undone, which the next one replaces. */
  let thought: number | undefined;
  let saving = $state(false);
  let gradeError = $state("");
  /** The grades that can be undone, oldest first. */
  let given = $state.raw<{ card: CardId; review: string; tookMs: number }[]>([]);

  async function load(find: () => Promise<void>) {
    if (loading) return;
    loading = true;
    error = "";
    try {
      await find();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  /** Words that are still being added. */
  const adding = new Set<Promise<unknown>>();

  function add(word: string) {
    const added = addWord(word);
    adding.add(added);
    return added.finally(() => adding.delete(added));
  }

  async function start() {
    // They should get a card too.
    const added = await Promise.allSettled(adding);
    // The list says which one failed, and it can be tried again.
    if (added.some(({ status }) => status === "rejected")) return;
    const practice = await stories.startPractice(chat);
    drill = practice.drill;
    construction = practice.construction;
    cards = new Map(practice.cards.map((card) => [card.simplified, card]));
    shownAt = performance.now();
  }

  async function open() {
    // Once the cards are settled, new words can't join them.
    if (chat.practice === "new") others = await getNewWords(chat.id);
    if (others.length === 0) await start();
  }
  load(open);

  let finishError = $state("");

  async function finish() {
    try {
      await stories.finishPractice(chat);
    } catch (e) {
      finishError = String(e);
    }
  }

  function show(next: Drill, withAnswer: boolean) {
    drill = next;
    answer = withAnswer;
    turn += 1;
    gradeError = "";
    shownAt = performance.now();
  }

  async function choose(grade: Grade) {
    if (!next || !answer || saving) return;
    saving = true;
    const card = next;
    const tookMs = thought ?? Math.round(performance.now() - shownAt);
    try {
      const graded = await gradeCard(chat.id, card, grade, tookMs);
      given = [...given, { card, review: graded.review, tookMs }];
      thought = undefined;
      show(graded.drill, false);
    } catch (e) {
      gradeError = `Couldn’t save the answer: ${e}`;
    } finally {
      saving = false;
    }
  }

  async function undo() {
    const last = given.at(-1);
    if (!last || saving) return;
    saving = true;
    try {
      const undone = await undoGrade(chat.id, last.review);
      given = given.slice(0, -1);
      const isSame = same(undone.left[0], last.card);
      thought = isSame ? last.tookMs : undefined;
      show(undone, isSame);
    } catch (e) {
      gradeError = `Couldn’t undo the last grade: ${e}`;
    } finally {
      saving = false;
    }
  }

  /** What a grade would do to the card, in short and in full. */
  function outcome(grade: Grade) {
    const days = drill.outcomes?.[grade];
    if (!days) return { short: "this session", full: "comes back in this session" };
    // Unlike in Anki, that isn't when it will be seen.
    return {
      short: `${days}d`,
      full: `due in ${days} ${days === 1 ? "day" : "days"}, and then comes back with a later story`,
    };
  }

  function onkeydown(event: KeyboardEvent) {
    // Holding a key down would otherwise go through one card after another.
    if (event.repeat) {
      if (event.key === "Enter" || event.key === " ") event.preventDefault();
      return;
    }
    const command = event.metaKey || event.ctrlKey;
    if (command && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "z") {
      event.preventDefault();
      undo();
      return;
    }
    if (command || event.altKey) return;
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
    {#if cards && total > 0}
      <span class="progress">
        {drill.done} of {total} done{#if drill.halfway > 0}
          {" "}· {drill.halfway} {drill.halfway === 1 ? "needs" : "need"} one more “good”
        {/if}
      </span>
      <button disabled={given.length === 0} title="Undo the last grade (⌘Z)" onclick={undo}>Undo</button>
    {/if}
  </header>

  <div class="middle">
    {#if error}
      <div class="error" role="alert">
        <p>Couldn’t find the words to practise: {error}</p>
        <button onclick={() => load(others.length > 0 ? start : open)}>Try again</button>
      </div>
    {:else if !cards && others.length > 0}
      <!-- As below: nothing should be chosen by a stray Return. -->
      <div class="end" tabindex="-1" {@attach focus}>
        <NewWords words={others} {add} />
        <div class="bottom">
          <button class="primary" aria-disabled={loading} onclick={() => load(start)}>Start drill</button>
        </div>
      </div>
    {:else if !cards}
      <p class="muted" role="status">Finding the words to practise…</p>
    {:else if word || pattern}
      {#key turn}
        <section class="card" aria-label="Flashcard">
          <h2 class={{ pattern }} lang="zh-Hans">{pattern?.pattern ?? word?.simplified}</h2>
          {#if answer}
            <div class="answer" aria-live="polite">
              {#if pattern}
                <AboutConstruction construction={pattern} />
              {:else if word}
                {#if word.looked_up > 0}
                  <p class="looked-up">
                    You looked this up {word.looked_up === 1 ? "once" : `${word.looked_up} times`} during the story.
                  </p>
                {/if}
                <Readings entries={word.entries} />
              {/if}
            </div>
            <div class="bottom">
              {#if gradeError}
                <p class="error" role="alert">{gradeError}</p>
              {/if}
              <div class="grades" role="group" aria-label="How well did you remember it?">
                {#each grades as { grade, name }, place (grade)}
                  <button
                    aria-disabled={saving}
                    aria-label={name}
                    title="{name} ({place + 1}): {outcome(grade).full}"
                    onclick={() => choose(grade)}
                    {@attach (node) => {
                      if (grade === "good") focus(node);
                    }}
                    >{name}<span class="outcome">{outcome(grade).short}</span>
                  </button>
                {/each}
              </div>
            </div>
          {:else}
            {#if gradeError}
              <p class="error" role="alert">{gradeError}</p>
            {/if}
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
            <p>Nothing in this chat is up for review.</p>
          {:else}
            <p>Done. You practised {total} {total === 1 ? "card" : "cards"}.</p>
          {/if}
        </div>
        {#if gradeError}
          <p class="error" role="alert">{gradeError}</p>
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
    text-align: right;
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

  /* Longer than a word. */
  .pattern {
    font-size: clamp(2rem, 9cqi, 3.25rem);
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

  /* A long answer or list of words scrolls, and the buttons stay in reach below it. */
  .bottom {
    text-align: center;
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

  .outcome {
    display: block;
    color: var(--muted);
    font-size: 0.8125rem;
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
