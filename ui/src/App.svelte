<script lang="ts">
  import { onMount } from "svelte";
  import Acknowledgements from "./Acknowledgements.svelte";
  import ApiKey from "./ApiKey.svelte";
  import Backups from "./Backups.svelte";
  import Constructions from "./Constructions.svelte";
  import Ideas from "./Ideas.svelte";
  import Settings from "./Settings.svelte";
  import Spending from "./Spending.svelte";
  import { Stories } from "./stories.svelte";
  import StoriesScreen from "./StoriesScreen.svelte";
  import WordLists from "./WordLists.svelte";
  import Words from "./Words.svelte";

  let screen = $state<
    | "stories"
    | "ideas"
    | "words"
    | "lists"
    | "constructions"
    | "settings"
    | "key"
    | "spending"
    | "backups"
    | "credits"
  >("stories");
  // Here, so that chats and requests carry on while another page is open.
  const stories = new Stories();
  onMount(() => {
    stories.list();
  });
</script>

{#if screen === "stories"}
  <StoriesScreen
    {stories}
    onwords={() => (screen = "words")}
    onsettings={() => (screen = "settings")}
  />
{:else if screen === "ideas"}
  <Ideas onback={() => (screen = "settings")} />
{:else if screen === "words"}
  <Words
    onback={() => (screen = "stories")}
    onconstructions={() => (screen = "constructions")}
    onlists={() => (screen = "lists")}
  />
{:else if screen === "lists"}
  <WordLists onback={() => (screen = "words")} />
{:else if screen === "constructions"}
  <Constructions onback={() => (screen = "words")} />
{:else if screen === "settings"}
  <Settings
    onback={() => (screen = "stories")}
    onideas={() => (screen = "ideas")}
    onkey={() => (screen = "key")}
    onspending={() => (screen = "spending")}
    onbackups={() => (screen = "backups")}
    oncredits={() => (screen = "credits")}
  />
{:else if screen === "key"}
  <ApiKey onback={() => (screen = "settings")} />
{:else if screen === "spending"}
  <Spending onback={() => (screen = "settings")} />
{:else if screen === "backups"}
  <Backups onback={() => (screen = "settings")} />
{:else}
  <Acknowledgements onback={() => (screen = "settings")} />
{/if}

<style>
  :global(:root) {
    color-scheme: light dark;
    --bg: #f7f5f0;
    --side: #efece4;
    --hover: #e4e0d6;
    --surface: #ffffff;
    --text: #23211e;
    --muted: #5f5a52;
    --line: #ddd8cd;
    --control-line: #858075;
    --accent: #2f5d50;
    --on-accent: #ffffff;
    --user: #e2ede7;
    --error: #9b2c1f;
    font-family: system-ui, sans-serif;
    line-height: 1.5;
    background: var(--bg);
    color: var(--text);
    /* Scrolling past the end of a list or a chat would otherwise pull the whole page along. */
    overscroll-behavior: none;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg: #181a19;
      --side: #1e2120;
      --hover: #2c302e;
      --surface: #222523;
      --text: #e8e6e1;
      --muted: #aca89f;
      --line: #383c39;
      --control-line: #757b77;
      --accent: #8cc4b0;
      --on-accent: #10201a;
      --user: #263b33;
      --error: #f2a093;
    }
  }

  :global(*) {
    box-sizing: border-box;
  }

  :global(body) {
    margin: 0;
  }

  :global(:lang(zh-Hans)) {
    font-family: "PingFang SC", "Hiragino Sans GB", "Noto Sans CJK SC", "Microsoft YaHei",
      sans-serif;
    font-size: 1.15rem;
    line-height: 1.7;
  }

  :global(button) {
    font: inherit;
    padding: 0.5rem 1.1rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    color: var(--text);
    cursor: pointer;
  }

  :global(button.primary) {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }

  :global(button:disabled) {
    border-color: var(--line);
    background: transparent;
    color: var(--muted);
    cursor: default;
  }

  :global(:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
