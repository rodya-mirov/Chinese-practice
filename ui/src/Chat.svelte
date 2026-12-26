<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    getStory,
    prepareStudy,
    retry,
    sendMessage,
    takeBack,
    type Chat as Story,
  } from "./api";
  import ChineseText, { type Picked } from "./ChineseText.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import WordPanel from "./WordPanel.svelte";

  interface Message {
    from: "app" | "user";
    text: string;
  }

  let { onback }: { onback: () => void } = $props();

  let story = $state<Story>();
  let storyError = $state("");
  let messages = $state<Message[]>([]);
  let replyError = $state("");
  let waiting = $state(false);
  let takingBack = false;
  let draft = $state("");
  let composer: HTMLTextAreaElement;
  let scroller: HTMLElement;
  // In study mode, words can be clicked to look them up.
  let study = $state(false);
  let studyReady = $state(false);
  let studyError = $state("");
  let picked = $state<Picked>();
  // Set once the screen is left, so that late results are dropped.
  let left = false;

  const canSend = $derived(!!story && !waiting && !replyError && draft.trim() !== "");

  const paragraphs = (text: string) => text.split(/\n{2,}/);

  const reveal = (node: Element) => node.scrollIntoView({ block: "nearest" });

  async function loadStory() {
    storyError = "";
    try {
      const result = await getStory();
      if (left) return;
      story = result;
      composer.focus();
    } catch (error) {
      if (!left) storyError = String(error);
    }
  }

  async function waitFor(request: Promise<string>) {
    replyError = "";
    waiting = true;
    composer.focus();
    try {
      const reply = await request;
      if (!left) messages.push({ from: "app", text: reply });
    } catch (error) {
      if (!left) replyError = String(error);
    } finally {
      waiting = false;
    }
  }

  function tryAgain() {
    if (story && !takingBack) waitFor(retry(story.id));
  }

  // For a message that will keep failing, such as one the model declines to answer.
  async function editFailed() {
    // A second click would find nothing left to take back.
    if (!story || takingBack) return;
    takingBack = true;
    try {
      await takeBack(story.id);
    } catch (error) {
      replyError = String(error);
      return;
    } finally {
      takingBack = false;
    }
    const failed = messages.pop();
    if (!failed) return;
    replyError = "";
    draft = draft.trim() === "" ? failed.text : `${failed.text}\n${draft}`;
    composer.focus();
  }

  function send() {
    if (!canSend || !story) return;
    const text = draft;
    messages.push({ from: "user", text });
    draft = "";
    waitFor(sendMessage(story.id, text));
  }

  async function getStudyReady() {
    studyError = "";
    try {
      await prepareStudy();
      studyReady = true;
      // Switching the mode off and on asks again, so an earlier request may have failed meanwhile.
      studyError = "";
    } catch (error) {
      if (!studyReady) studyError = String(error);
    }
  }

  async function toggleStudy() {
    // The panel changes the width of the text, so keep the paragraph being read in place.
    const top = scroller.getBoundingClientRect().top;
    const reading = [...scroller.querySelectorAll("h1, p")].find(
      (paragraph) => paragraph.getBoundingClientRect().bottom > top,
    );
    const before = reading?.getBoundingClientRect().top ?? 0;

    study = !study;
    picked = undefined;
    if (study && !studyReady) getStudyReady();

    await tick();
    if (reading) scroller.scrollTop += reading.getBoundingClientRect().top - before;
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Enter" || event.shiftKey) return;
    // WebKit fires compositionend before the keydown of the Enter that confirms an input
    // method choice, so isComposing is already false there; only keyCode 229 reveals it.
    if (event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    send();
  }

  onMount(() => {
    loadStory();
    return () => (left = true);
  });
</script>

{#snippet chinese(text: string)}
  <ChineseText {text} study={study && studyReady} {picked} onpick={(word) => (picked = word)} />
{/snippet}

<main class={{ study }}>
  <header>
    <button onclick={onback}>← Back</button>
    <!-- Pressing the mouse leaves the focus in the message box. -->
    <button
      class={["mode", { primary: study }]}
      aria-label="Study mode"
      aria-pressed={study}
      title="Study mode: click a word to see its pinyin and meaning"
      onclick={toggleStudy}
      onmousedown={(event) => event.preventDefault()}>ā</button>
  </header>

  <div class="scroller" bind:this={scroller}>
    <div class="column">
      <div class="messages" role="log">
        {#if story}
          <article class="app">
            <h1 lang="zh-Hans">{@render chinese(story.title)}</h1>
            {#each paragraphs(story.text) as paragraph}
              <p lang="zh-Hans">{@render chinese(paragraph)}</p>
            {/each}
          </article>
        {/if}
        {#each messages as message}
          <article class={message.from} {@attach reveal}>
            <span class="hidden">{message.from === "user" ? "You:" : "Reply:"}</span>
            {#each paragraphs(message.text) as paragraph}
              <p lang="zh-Hans">{@render chinese(paragraph)}</p>
            {/each}
          </article>
        {/each}
      </div>

      {#if !story && !storyError}
        <p class="status" role="status">Loading story…</p>
      {:else if waiting}
        <p class="status" role="status" {@attach reveal}>Waiting for a reply…</p>
      {/if}

      {#if storyError}
        <div class="error" role="alert">
          <p>Couldn’t load the story: {storyError}</p>
          <button onclick={loadStory}>Try again</button>
        </div>
      {:else if replyError}
        <div class="error" role="alert" {@attach reveal}>
          <p>Couldn’t get a reply: {replyError}</p>
          <button onclick={tryAgain}>Try again</button>
          <button onclick={editFailed}>Edit message</button>
        </div>
      {/if}
    </div>
  </div>

  {#if study}
    <div class="panel">
      <WordPanel
        ready={studyReady}
        error={studyError}
        word={picked?.word}
        onretry={getStudyReady}
      />
    </div>
  {/if}

  <form
    class="column"
    onsubmit={(event) => {
      event.preventDefault();
      send();
      composer.focus();
    }}
  >
    <textarea
      bind:this={composer}
      bind:value={draft}
      {onkeydown}
      lang="zh-Hans"
      rows="2"
      aria-label="Your message"></textarea>
    <button class="primary" disabled={!canSend}>Send</button>
  </form>

  <footer>
    <!-- The dropdown would otherwise keep the focus, and typing there picks another model. -->
    <ModelPicker focusText={() => composer.focus()} />
  </footer>
</main>

<style>
  main {
    display: grid;
    grid-template: auto minmax(0, 1fr) auto auto / minmax(0, 1fr);
    height: 100dvh;
  }

  main.study {
    grid-template-columns: minmax(0, 1fr) clamp(17rem, 30vw, 24rem);
  }

  .panel {
    display: grid;
    grid-area: 2 / 2 / -1 / 3;
    border-left: 1px solid var(--line);
  }

  /* Too narrow for the panel to fit beside the text, so it goes below. */
  @media (max-width: 44rem) {
    main.study {
      grid-template: auto minmax(0, 1fr) 35dvh auto auto / minmax(0, 1fr);
    }

    .panel {
      grid-area: auto;
      border-top: 1px solid var(--line);
      border-left: none;
    }
  }

  header {
    display: flex;
    justify-content: space-between;
    grid-column: 1 / -1;
    padding: 0.625rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .mode {
    min-width: 2.75rem;
    padding-inline: 0;
    font-size: 1.25rem;
    line-height: 1.2;
  }

  .scroller {
    min-height: 0;
    overflow-y: auto;
  }

  .column {
    width: 100%;
    /* Grows with the window, up to a line length that is still easy to follow. */
    max-width: clamp(44rem, 75vw, 72rem);
    margin: 0 auto;
    padding: 1rem;
  }

  /* A click that moves a little would otherwise select text instead of looking up the word. */
  .study .messages {
    -webkit-user-select: none;
    user-select: none;
  }

  .messages {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  article {
    overflow-wrap: anywhere;
  }

  article.app {
    padding: 1rem 1.25rem;
    border: 1px solid var(--line);
    border-radius: 0.5rem;
    background: var(--surface);
  }

  article.user {
    align-self: flex-end;
    max-width: 85%;
    padding: 0.5rem 1rem;
    border-radius: 0.5rem;
    background: var(--user);
  }

  h1 {
    margin: 0 0 0.5rem;
    font-weight: 600;
  }

  article p {
    margin: 0;
    white-space: pre-wrap;
  }

  article p + p {
    margin-top: 0.75em;
  }

  .status {
    color: var(--muted);
  }

  .error {
    margin-top: 1rem;
    color: var(--error);
    overflow-wrap: anywhere;
  }

  .error p {
    margin: 0 0 0.5rem;
  }

  form {
    display: flex;
    align-items: flex-end;
    gap: 0.75rem;
  }

  footer {
    justify-self: end;
    padding: 0 1rem 0.5rem;
  }

  textarea {
    flex: 1;
    min-width: 0;
    padding: 0.375rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    resize: none;
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
