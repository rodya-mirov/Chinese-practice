<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import Chat from "./Chat.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import Sidebar from "./Sidebar.svelte";
  import type { Stories } from "./stories.svelte";

  let { stories, onsettings }: { stories: Stories; onsettings: () => void } = $props();

  // Too narrow for the sidebar to fit beside the text, so it opens over it.
  const narrow = new MediaQuery("max-width: 48rem");
  let over = $state(false);
  let content: HTMLElement;
</script>

<div class="screen">
  <Sidebar
    {stories}
    {onsettings}
    narrow={narrow.current}
    bind:over
    focusText={() => content.querySelector("textarea")?.focus()}
  />

  <!-- Usable again at once when the sidebar closes, so that a chat can take the focus. -->
  <div class="content" bind:this={content} inert={narrow.current && over}>
    {#if stories.chat}
      <!-- Drawn anew for each chat, so that nothing carries over from the last one. -->
      {#key stories.chat}
        <Chat chat={stories.chat} {stories} />
      {/key}
    {:else}
      <main>
        <div class="middle">
          {#if stories.showing === undefined}
            <h1>Chinese Practice</h1>
            <button class="primary" onclick={() => stories.newStory()} disabled={stories.writing}>
              New story
            </button>
          {:else if stories.showing !== "new"}
            {#if stories.openError}
              <div class="error" role="alert">
                <p>Couldn’t open this chat: {stories.openError}</p>
                <button onclick={() => stories.showing && stories.open(stories.showing)}>
                  Try again
                </button>
              </div>
            {/if}
          {:else if stories.storyError}
            <div class="error" role="alert">
              <p>Couldn’t load the story: {stories.storyError}</p>
              <button onclick={() => stories.newStory()}>Try again</button>
            </div>
          {:else}
            <p class="status" role="status">Writing a story…</p>
          {/if}
        </div>
        <footer><ModelPicker /></footer>
      </main>
    {/if}
  </div>
</div>

<style>
  .screen {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    height: 100dvh;
  }

  /* What is inside goes by the width that the sidebar leaves. */
  .content {
    container-type: inline-size;
  }

  main {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    height: 100dvh;
  }

  .middle {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 2rem;
    overflow-y: auto;
  }

  h1 {
    margin: 0 0 1.5rem;
    font-size: 2rem;
    font-weight: 600;
    text-align: center;
  }

  .status {
    color: var(--muted);
  }

  .error {
    max-width: 34rem;
    color: var(--error);
    overflow-wrap: anywhere;
  }

  .error p {
    margin: 0 0 0.5rem;
  }

  footer {
    justify-self: end;
    padding: 0 1rem 0.5rem;
  }
</style>
