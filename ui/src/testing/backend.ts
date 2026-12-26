import { mockIPC } from "@tauri-apps/api/mocks";
import type { Model } from "../api";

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
    choose_model: ({ id }) => {
      chosen = id;
    },
    get_story: () => ({ id: "cat", title: "小猫", text: "我有一只小猫。\n\n它很小。" }),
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

/** Lets everything that has already been answered reach the screen. */
export const settle = () => new Promise((resolve) => setTimeout(resolve));

/** An answer that waits until the test gives it. */
export function later() {
  let resolve!: (value: unknown) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise((a, b) => ([resolve, reject] = [a, b]));
  return { promise, resolve, reject };
}
