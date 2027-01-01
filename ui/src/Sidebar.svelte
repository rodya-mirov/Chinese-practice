<script lang="ts">
  import { tick } from "svelte";
  import { quit } from "./api";
  import Icon, { type IconName } from "./Icon.svelte";
  import type { Stories } from "./stories.svelte";

  interface Props {
    stories: Stories;
    /** Whether the sidebar opens over the text, which can't be used meanwhile. */
    narrow: boolean;
    /** Whether it is open, if the window is narrow. */
    over: boolean;
    onwords: () => void;
    onsettings: () => void;
    /** Moves the focus to the message box, if there is one. */
    focusText: () => void;
  }

  let { stories, narrow, over = $bindable(), onwords, onsettings, focusText }: Props = $props();

  const open = $derived(narrow ? over : stories.sidebar);
  const covering = $derived(narrow && over);

  let today = $state(new Date());
  let root: HTMLElement;

  async function toggle() {
    if (narrow) over = !over;
    else stories.sidebar = !stories.sidebar;
    // The button that was pressed is gone, and its counterpart takes the focus.
    await tick();
    focusToggle();
  }

  const focusToggle = () => root.querySelector<HTMLElement>("[data-toggle]")?.focus();

  /** After something was chosen, the text matters again. What was clicked is gone. */
  async function uncover() {
    if (!covering) return;
    over = false;
    await tick();
    focusToggle();
    focusText();
  }

  function show(id: string) {
    uncover();
    if (id === "new") stories.showing = id;
    else stories.open(id);
  }

  /** The menu of a chat in the list, where it was right-clicked. */
  let menu = $state.raw<{ id: string; x: number; y: number; from: HTMLElement }>();

  function openMenu(event: MouseEvent & { currentTarget: HTMLElement }, id: string) {
    event.preventDefault();
    menu = { id, x: event.clientX, y: event.clientY, from: event.currentTarget };
  }

  /** Moves the menu back inside the window, and the focus into the menu. */
  function place(node: HTMLElement) {
    const { width, height } = node.getBoundingClientRect();
    node.style.left = `${Math.max(0, Math.min(menu!.x, innerWidth - width))}px`;
    node.style.top = `${Math.max(0, Math.min(menu!.y, innerHeight - height))}px`;
    node.querySelector("button")?.focus();
  }

  async function showOrigin(id: string) {
    menu = undefined;
    // First, because the page takes the focus when it opens.
    await uncover();
    stories.showOrigin(id);
  }

  function toggleDay(date: string) {
    if (!stories.collapsed.delete(date)) stories.collapsed.add(date);
  }

  function dayName(date: string) {
    const [year, month, day] = date.split("-").map(Number);
    const is = (daysAgo: number) => {
      const other = new Date(today.getFullYear(), today.getMonth(), today.getDate() - daysAgo);
      return other.getTime() === new Date(year, month - 1, day).getTime();
    };
    if (is(0)) return "Today";
    if (is(1)) return "Yesterday";
    return new Date(year, month - 1, day).toLocaleDateString("en-US", {
      weekday: "short",
      month: "short",
      day: "numeric",
      year: year === today.getFullYear() ? undefined : "numeric",
    });
  }
</script>

<svelte:window
  onfocus={() => (today = new Date())}
  onblur={() => (menu = undefined)}
  onresize={() => (menu = undefined)}
  onpointerdown={(event) => {
    if (!(event.target as Element).closest("[role=menu]")) menu = undefined;
  }}
  onkeydown={(event) => {
    if (event.key === "Tab") menu = undefined;
    if (event.key !== "Escape") return;
    if (menu) {
      menu.from.focus();
      menu = undefined;
    } else if (covering) toggle();
  }}
/>

{#snippet icon(name: IconName, label: string, onclick: () => void)}
  <button class="icon" aria-label={label} title={label} {onclick}><Icon {name} /></button>
{/snippet}

<div class="root" bind:this={root}>
  {#if !open || narrow}
    <nav class="strip" aria-label="Main" inert={covering}>
      <button
        class="icon"
        data-toggle={open ? undefined : ""}
        aria-label="Show sidebar"
        title="Show sidebar"
        aria-expanded="false"
        onclick={toggle}><Icon name="sidebar" /></button>
      {@render icon("plus", "New story", () => show("new"))}
      {#if stories.storyError}
        {@render icon("warning", "Couldn’t get a new story", () => show("new"))}
      {/if}
      <span class="space"></span>
      {@render icon("words", "Words", onwords)}
      {@render icon("settings", "Settings", onsettings)}
      {@render icon("quit", "Quit", quit)}
    </nav>
  {/if}

  {#if covering}
    <!-- The keyboard has Escape and the "Hide sidebar" button. -->
    <div class="backdrop" role="presentation" onclick={toggle}></div>
  {/if}

  {#if open}
    <nav class={["full", { covering }]} aria-label="Stories">
      <div class="top">
        <button class="primary" onclick={() => show("new")}>New story</button>
        <button
          class="icon"
          data-toggle
          aria-label="Hide sidebar"
          title="Hide sidebar"
          aria-expanded="true"
          onclick={toggle}><Icon name="sidebar" /></button>
      </div>

      <div class="list" onscroll={() => (menu = undefined)}>
        {#if stories.writing || stories.storyError}
          <button
            class="row status"
            aria-current={stories.showing === "new" ? "true" : undefined}
            onclick={() => show("new")}>
            {stories.writing ? "Writing a story…" : "Couldn’t get a new story"}
          </button>
        {/if}

        {#if stories.listError}
          <div class="error" role="alert">
            <p>{stories.listError}</p>
            <button class="small" onclick={() => stories.list()}>Try again</button>
          </div>
        {/if}

        {#each stories.days as { date, chats } (date)}
          <section>
            <h2>
              <button class="day" aria-expanded={!stories.collapsed.has(date)} onclick={() => toggleDay(date)}>
                {dayName(date)}
                <span class={["arrow", { collapsed: stories.collapsed.has(date) }]}><Icon name="down" /></span>
              </button>
            </h2>
            {#if !stories.collapsed.has(date)}
              <ul>
                {#each chats as { id, title, practised } (id)}
                  <li>
                    <button
                      class={["row", "chat", { practised }]}
                      {title}
                      aria-current={stories.showing === id ? "true" : undefined}
                      onclick={() => show(id)}
                      oncontextmenu={(event) => openMenu(event, id)}>
                      <span class="title" lang="zh-Hans">{title}</span>
                      {#if practised}
                        <span class="done"><Icon name="check" /><span class="hidden">practised</span></span>
                      {/if}
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>
        {/each}
      </div>

      <div class="bottom">
        <button class="row" onclick={onwords}><Icon name="words" />Words</button>
        <button class="row" onclick={onsettings}><Icon name="settings" />Settings</button>
        <button class="row" onclick={() => quit()}><Icon name="quit" />Quit</button>
      </div>
    </nav>
  {/if}

  {#if menu}
    {#key menu}
      <div class="menu" role="menu" {@attach place}>
        <button class="row" role="menuitem" onclick={() => menu && showOrigin(menu.id)}>How this was made</button>
      </div>
    {/key}
  {/if}
</div>

<style>
  .root {
    display: flex;
    height: 100dvh;
  }

  nav {
    display: flex;
    flex-direction: column;
    background: var(--side);
    border-right: 1px solid var(--line);
  }

  .strip {
    align-items: center;
    gap: 0.25rem;
    width: 3rem;
    padding: 0.625rem 0;
  }

  .space {
    flex: 1;
  }

  .full {
    width: 15rem;
  }

  .covering {
    position: fixed;
    inset: 0 auto 0 0;
    z-index: 2;
    width: min(17rem, 85vw);
    box-shadow: 0 0 1.5rem rgb(0 0 0 / 0.25);
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1;
    background: rgb(0 0 0 / 0.25);
  }

  .menu {
    position: fixed;
    z-index: 3;
    padding: 0.25rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
    box-shadow: 0 0.25rem 1rem rgb(0 0 0 / 0.2);
  }

  .top {
    display: flex;
    gap: 0.5rem;
    padding: 0.625rem 0.75rem;
  }

  .top .primary {
    flex: 1;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 2.5rem;
    height: 2.5rem;
    padding: 0;
  }

  .icon,
  .row,
  .day {
    border-color: transparent;
    background: transparent;
  }

  .icon:hover:enabled,
  .row:hover,
  .day:hover {
    background: var(--hover);
  }

  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0.25rem 0.75rem 0.75rem;
  }

  .row {
    display: block;
    width: 100%;
    padding: 0.25rem 0.625rem;
    overflow: hidden;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chat {
    display: flex;
    align-items: center;
    gap: 0.375rem;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: 1rem;
    text-overflow: ellipsis;
  }

  .practised .title {
    color: var(--muted);
  }

  .done {
    position: relative;
    color: var(--accent);
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .row[aria-current] {
    background: var(--user);
  }

  .status {
    color: var(--muted);
    font-size: 0.9375rem;
  }

  .small {
    margin: 0.25rem 0 0.5rem 0.625rem;
    padding: 0.125rem 0.625rem;
    font-size: 0.875rem;
  }

  .error {
    color: var(--error);
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }

  .error p {
    margin: 0.25rem 0.625rem;
  }

  h2 {
    margin: 0.75rem 0 0.125rem;
    font: inherit;
  }

  .day {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 0.125rem 0.375rem 0.125rem 0.625rem;
    color: var(--muted);
    font-size: 0.8125rem;
    font-weight: 600;
  }

  .arrow.collapsed {
    transform: rotate(-90deg);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .bottom {
    padding: 0.5rem 0.75rem;
    border-top: 1px solid var(--line);
  }

  .bottom .row {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    padding-block: 0.375rem;
  }
</style>
