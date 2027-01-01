<script lang="ts">
  import { onMount, tick } from "svelte";
  import { logLookup } from "./api";
  import ChineseText, { type Picked } from "./ChineseText.svelte";
  import Icon from "./Icon.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import type { LiveChat, Stories } from "./stories.svelte";
  import WordPanel from "./WordPanel.svelte";

  let { chat, stories }: { chat: LiveChat; stories: Stories } = $props();

  let composer: HTMLTextAreaElement;
  let scroller: HTMLElement;
  // In study mode, words can be clicked to look them up.
  const study = $derived(stories.study);
  let picked = $state<Picked>();

  const practiceLabels = {
    new: "Mark practice",
    started: "Continue practice",
    finished: "Practised",
  };

  const paragraphs = (text: string) => text.split(/\n{2,}/);

  const reveal = (node: Element) => node.scrollIntoView({ block: "nearest" });

  function send() {
    chat.send();
    composer.focus();
  }

  function tryAgain() {
    chat.retry();
    composer.focus();
  }

  // For a message that will keep failing, such as one the model declines to answer.
  async function editFailed() {
    await chat.edit();
    composer?.focus();
  }

  async function toggleStudy() {
    // The panel changes the width of the text, so keep the paragraph being read in place.
    const top = scroller.getBoundingClientRect().top;
    const reading = [...scroller.querySelectorAll("h1, p")].find(
      (paragraph) => paragraph.getBoundingClientRect().bottom > top,
    );
    const before = reading?.getBoundingClientRect().top ?? 0;

    stories.study = !stories.study;
    picked = undefined;
    if (stories.study && !stories.studyReady) stories.prepareStudy();

    await tick();
    if (reading) scroller.scrollTop += reading.getBoundingClientRect().top - before;
  }

  function pick(word: Picked, message: number | null) {
    // Clicking the same place again doesn't look anything up.
    if (word.place === picked?.place) return;
    picked = word;
    logLookup(word.word, chat.id, message).catch((error) => console.error(error));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Enter" || event.shiftKey) return;
    // WebKit fires compositionend before the keydown of the Enter that confirms an input
    // method choice, so isComposing is already false there; only keyCode 229 reveals it.
    if (event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    send();
  }

  function onscroll() {
    // The last of these can come after the chat was closed.
    if (scroller) chat.scroll = scroller.scrollTop;
  }

  onMount(() => {
    composer.focus();
    // By now the messages have scrolled to the newest one.
    if (chat.scroll !== undefined) scroller.scrollTop = chat.scroll;
  });
</script>

{#snippet chinese(text: string, message: number | null)}
  <ChineseText {text} study={study && stories.studyReady} {picked} onpick={(word) => pick(word, message)} />
{/snippet}

<main class={{ study }}>
  <header>
    <button
      class="mode"
      aria-label="How this was made"
      title="How this was made"
      onclick={() => stories.showOrigin(chat.id)}><Icon name="info" /></button>
    <!-- Pressing the mouse leaves the focus in the message box. -->
    <button
      class={["mode", { primary: study }]}
      aria-label="Study mode"
      aria-pressed={study}
      title="Study mode: click a word to see its pinyin and meaning"
      onclick={toggleStudy}
      onmousedown={(event) => event.preventDefault()}>ā</button>
  </header>

  <div
    class="scroller"
    bind:this={scroller}
    {onscroll}
  >
    <div class="column">
      <div class="messages" role="log">
        <article class="app">
          <h1 lang="zh-Hans">{@render chinese(chat.title, null)}</h1>
          {#if chat.dialect}
            <div class="dialect">{chat.dialect}</div>
          {/if}
          {#each paragraphs(chat.text) as paragraph}
            <p lang="zh-Hans">{@render chinese(paragraph, null)}</p>
          {/each}
        </article>
        {#each chat.messages as message, place}
          <article class={message.sender} {@attach reveal}>
            <span class="hidden">{message.sender === "user" ? "You:" : "Reply:"}</span>
            {#each paragraphs(message.text) as paragraph}
              <p lang="zh-Hans">{@render chinese(paragraph, place)}</p>
            {/each}
          </article>
        {/each}
      </div>

      {#if chat.waiting}
        <p class="status" role="status" {@attach reveal}>Waiting for a reply…</p>
      {:else if chat.unanswered}
        <div class="error" role="alert" {@attach reveal}>
          <p>
            {chat.error ? `Couldn’t get a reply: ${chat.error}` : "This message never got a reply."}
          </p>
          <button onclick={tryAgain}>Try again</button>
          <button onclick={editFailed}>Edit message</button>
        </div>
      {/if}
    </div>
  </div>

  {#if study}
    <div class="panel">
      <WordPanel
        ready={stories.studyReady}
        error={stories.studyError}
        word={picked?.word}
        onretry={() => stories.prepareStudy()}
      />
    </div>
  {/if}

  <form
    class="column"
    onsubmit={(event) => {
      event.preventDefault();
      send();
    }}
  >
    <textarea
      bind:this={composer}
      bind:value={chat.draft}
      {onkeydown}
      lang="zh-Hans"
      rows="6"
      aria-label="Your message"></textarea>
    <button class="primary" disabled={!chat.canSend}>Send</button>
  </form>

  <footer>
    <button
      disabled={chat.practice === "finished"}
      title={chat.practice === "finished"
        ? undefined
        : "Practise the words of this chat that you looked up or that are up for review"}
      onclick={() => (stories.practising = chat.id)}>{practiceLabels[chat.practice]}</button>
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
    grid-template-columns: minmax(0, 1fr) clamp(17rem, 30cqi, 24rem);
  }

  .panel {
    display: grid;
    grid-area: 2 / 2 / -1 / 3;
    border-left: 1px solid var(--line);
  }

  /* Too narrow for the panel to fit beside the text, so it goes below. */
  @container (max-width: 40rem) {
    main.study {
      grid-template: auto minmax(0, 1fr) 35dvh auto auto / minmax(0, 1fr);
    }

    .panel {
      grid-area: auto;
      border-top: 1px solid var(--line);
      border-left: none;
    }

    /* The panel already takes much of the height. */
    .study textarea {
      max-height: 15dvh;
    }
  }

  header {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    grid-column: 1 / -1;
    padding: 0.625rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .mode {
    display: grid;
    place-items: center;
    min-width: 2.75rem;
    padding-inline: 0;
    font-size: 1.25rem;
    line-height: 1.2;
  }

  .scroller {
    /* Holds the hidden labels of the messages, which would otherwise make the page itself scroll. */
    position: relative;
    min-height: 0;
    overflow-y: auto;
    /* Underlining replaces the text, which makes WebKit lose its place and jump. */
    overflow-anchor: none;
  }

  .column {
    width: 100%;
    /* Grows with the window, up to a line length that is still easy to follow. */
    max-width: clamp(44rem, 75cqi, 72rem);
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

  .dialect {
    margin: -0.25rem 0 0.5rem;
    color: var(--muted);
    font-size: 0.875rem;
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
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0 1rem 0.5rem;
  }

  footer button {
    padding: 0.25rem 0.75rem;
    font-size: 0.9375rem;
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
    /* Leaves room for the conversation in a small window. */
    max-height: 35dvh;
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
