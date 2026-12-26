<script lang="ts">
  import { onMount } from "svelte";
  import { getStory, sendMessage, type Story } from "./api";
  import ModelPicker from "./ModelPicker.svelte";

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
  let draft = $state("");
  let composer: HTMLTextAreaElement;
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

  // Also the retry: a failed message stays last in the list and is sent again as is.
  async function requestReply() {
    const last = messages.at(-1);
    if (!last) return;
    replyError = "";
    waiting = true;
    composer.focus();
    try {
      const reply = await sendMessage(last.text);
      if (!left) messages.push({ from: "app", text: reply });
    } catch (error) {
      if (!left) replyError = String(error);
    } finally {
      waiting = false;
    }
  }

  // For a message that will keep failing, such as one the model declines to answer.
  function editFailed() {
    const failed = messages.pop();
    if (!failed) return;
    replyError = "";
    draft = draft.trim() === "" ? failed.text : `${failed.text}\n${draft}`;
    composer.focus();
  }

  function send() {
    if (!canSend) return;
    messages.push({ from: "user", text: draft });
    draft = "";
    requestReply();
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

<main>
  <header>
    <button onclick={onback}>← Back</button>
    <!-- The dropdown would otherwise keep the focus, and typing there picks another model. -->
    <ModelPicker onchosen={() => composer.focus()} />
  </header>

  <div class="scroller">
    <div class="column">
      <div class="messages" role="log">
        {#if story}
          <article class="app">
            <h1 lang="zh-Hans">{story.title}</h1>
            {#each paragraphs(story.text) as paragraph}
              <p lang="zh-Hans">{paragraph}</p>
            {/each}
          </article>
        {/if}
        {#each messages as message}
          <article class={message.from} {@attach reveal}>
            <span class="hidden">{message.from === "user" ? "You:" : "Reply:"}</span>
            {#each paragraphs(message.text) as paragraph}
              <p lang="zh-Hans">{paragraph}</p>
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
          <button onclick={requestReply}>Try again</button>
          <button onclick={editFailed}>Edit message</button>
        </div>
      {/if}
    </div>
  </div>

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
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100dvh;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.625rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .scroller {
    flex: 1;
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
