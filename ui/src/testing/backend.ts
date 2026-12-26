import { mockIPC } from "@tauri-apps/api/mocks";
import { screen } from "@testing-library/svelte";
import type { UserEvent } from "@testing-library/user-event";
import type { Chat, Model } from "../api";

type Command = (args: any) => unknown;

export const models: Model[] = [
  { id: "a/haiku", name: "Claude Haiku" },
  { id: "a/sonnet", name: "Claude Sonnet" },
  { id: "b/gpt", name: "GPT" },
];

/** Commands that a test ran into without having planned for them. */
export const unexpected: string[] = [];

/**
 * Answers the interface's commands in place of the Rust side. It keeps the chosen model, as the
 * real one does. Returns a function that gives the arguments of every call to a command so far.
 */
export function fakeBackend(commands: Record<string, Command> = {}) {
  const calls: { name: string; args: unknown }[] = [];
  let chosen = models[0].id;
  const all: Record<string, Command> = {
    get_models: () => ({ all: models, chosen }),
    list_chats: () => [],
    choose_model: ({ id }) => {
      chosen = id;
    },
    get_story: () => chat("小猫", { id: "cat", text: "我有一只小猫。\n\n它很小。" }),
    ...commands,
  };
  mockIPC((name, args) => {
    calls.push({ name, args });
    if (!all[name]) {
      unexpected.push(name);
      throw `unexpected command: ${name}`;
    }
    return all[name](args);
  });
  return (name: string) => calls.filter((call) => call.name === name).map((call) => call.args);
}

/** A chat whose id is its title, unless something else is given. */
export const chat = (title: string, more: Partial<Chat> = {}): Chat => ({
  id: title,
  title,
  text: "从前……",
  messages: [],
  unanswered: false,
  ...more,
});

/** Whether the window is too narrow for the sidebar to fit beside the text. */
export function setNarrow(matches: boolean) {
  window.matchMedia = () => Object.assign(new EventTarget(), { matches }) as MediaQueryList;
}

/** The one in the sidebar, or in the strip that is left of it. The placeholder has one too. */
export const newStory = (user: UserEvent) =>
  user.click(screen.getAllByRole("button", { name: "New story" })[0]);

/** Lets everything that has already been answered reach the screen. */
export const settle = () => new Promise((resolve) => setTimeout(resolve));

/** An answer that waits until the test gives it. */
export function later() {
  let resolve!: (value: unknown) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise((a, b) => ([resolve, reject] = [a, b]));
  return { promise, resolve, reject };
}
