<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import Chat from "./Chat.svelte";
  import NewStory from "./NewStory.svelte";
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
    {:else if stories.showing === "new"}
      <NewStory {stories} />
    {:else}
      <main>
        {#if stories.openError}
          <div class="error" role="alert">
            <p>Couldn’t open this chat: {stories.openError}</p>
            <button onclick={() => stories.open(stories.showing)}>Try again</button>
          </div>
        {/if}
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
    height: 100dvh;
    padding: 2rem;
    overflow-y: auto;
  }

  .error {
    max-width: 34rem;
    margin: auto;
    color: var(--error);
    overflow-wrap: anywhere;
  }

  .error p {
    margin: 0 0 0.5rem;
  }
</style>
