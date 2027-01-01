import { mockIPC } from "@tauri-apps/api/mocks";
import { screen } from "@testing-library/svelte";
import type { UserEvent } from "@testing-library/user-event";
import type { Chat, Dialect, Level, Model, Outlook, StoryChoices, StoryOptions } from "../api";

type Command = (args: any) => unknown;

export const models: Model[] = [
  { id: "a/haiku", name: "Claude Haiku" },
  { id: "a/sonnet", name: "Claude Sonnet" },
  { id: "b/gpt", name: "GPT" },
];

export const dialects: Dialect[] = [
  { id: "standard", name: "Standard Mandarin" },
  { id: "dongbei", name: "东北话" },
];

export const vocabulary: Level[] = [
  { id: "hsk-1", name: "HSK 1", summary: "About 300 words." },
  { id: "unrestricted", name: "No restrictions", summary: "Any words." },
];

export const grammar: Level[] = [
  { id: "beginner", name: "Beginner", summary: "Short sentences." },
  { id: "unrestricted", name: "No restrictions", summary: "Any sentences." },
];

/** What is chosen until a test chooses something else. */
export const firstOptions: StoryOptions = {
  dialect: dialects[0].id,
  review_words: 5,
  vocabulary: vocabulary[0].id,
  grammar: grammar[0].id,
  pack: "default",
};

export const packs: StoryChoices["packs"] = [
  { id: "default", name: "Default", usable: true },
  { id: "travel", name: "Travel", usable: true },
  { id: "new", name: "Marriage", usable: false },
];

/** Commands that a test ran into without having planned for them. */
export const unexpected: string[] = [];

/**
 * Answers the interface's commands in place of the Rust side. It keeps the chosen model and
 * story options, as the real one does. Returns a function that gives the arguments of every call to a command so far.
 */
export function fakeBackend(commands: Record<string, Command> = {}) {
  const calls: { name: string; args: unknown }[] = [];
  let chosen = models[0].id;
  let options = firstOptions;
  const all: Record<string, Command> = {
    get_models: () => ({ all: models, chosen }),
    list_chats: () => [],
    choose_model: ({ id }) => {
      chosen = id;
    },
    get_story_options: () => ({
      dialects,
      vocabulary,
      grammar,
      most_review_words: 10,
      packs,
      chosen: options,
    }),
    save_story_options: (args) => {
      options = args.options;
    },
    get_story: () => chat("小猫", { id: "cat", text: "我有一只小猫。\n\n它很小。" }),
    log_lookup: () => null,
    get_up_for_review: () => ({ due: 0, new: 0 }),
    get_outlook: () => outlook(),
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

/** Counts of nothing, unless something else is given. */
export const outlook = (more: Partial<Outlook> = {}): Outlook => ({
  new: 0,
  due: 0,
  week: 0,
  later: 0,
  days: Array.from({ length: 14 }, (_, i) => ({ date: `2027-01-${10 + i}`, words: 0 })),
  ...more,
});

/** A chat whose id is its title, unless something else is given. */
export const chat = (title: string, more: Partial<Chat> = {}): Chat => ({
  id: title,
  title,
  text: "从前……",
  dialect: null,
  messages: [],
  unanswered: false,
  practice: "new",
  ...more,
});

/** Whether the window is too narrow for the sidebar to fit beside the text. */
export function setNarrow(matches: boolean) {
  window.matchMedia = () => Object.assign(new EventTarget(), { matches }) as MediaQueryList;
}

/** Goes to the new-story screen and asks for a story, with the options as they are. */
export async function newStory(user: UserEvent) {
  await user.click(screen.getByRole("button", { name: "New story" }));
  // The button waits for the options.
  await settle();
  await user.click(screen.getByRole("button", { name: "Write story" }));
}

/** Lets everything that has already been answered reach the screen. */
export const settle = () => new Promise((resolve) => setTimeout(resolve));

/** An answer that waits until the test gives it. */
export function later() {
  let resolve!: (value: unknown) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise((a, b) => ([resolve, reject] = [a, b]));
  return { promise, resolve, reject };
}
