import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { GivenIdeas, Ideas } from "./api";
import App from "./App.svelte";
import { fakeBackend, settle } from "./testing/backend";

const few: Ideas = {
  people: ["a doctor", "a cat"],
  places: ["in a taxi"],
  situations: ["someone finds a note", "a small lie gets bigger"],
};

/** Keeps the ideas, and refuses what the real one refuses in these tests. */
function ideasBackend(first: Ideas = few) {
  let saved = first;
  return {
    get_language_data: () => ({ state: "ready" }),
    get_ideas: () => saved,
    save_ideas: ({ ideas }: { ideas: Ideas }) => {
      for (const list of Object.values(ideas) as string[][]) {
        if (list.length === 0) throw "Each list needs at least one idea.";
        if (new Set(list).size < list.length) throw "Already in this list.";
      }
      return (saved = ideas);
    },
    add_original_ideas: () => (saved = { ...saved, people: [...saved.people, "a waiter"] }),
    start_ideas_over: () => (saved = { ...saved, people: ["a waiter"] }),
    get_idea_example: ({ given }: { given: GivenIdeas }) => `About ${JSON.stringify(given)}`,
  };
}

const button = (name: string) => screen.getByRole("button", { name });
const field = (name: string) => screen.getByRole<HTMLInputElement>("textbox", { name });
const shown = (name: string) =>
  within(within(screen.getByRole("region", { name })).getByRole("list"))
    .getAllByRole<HTMLInputElement>("textbox")
    .map((input) => input.value);

async function openIdeas() {
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("Settings"));
  await user.click(button("Story ideas"));
  await settle();
  return user;
}

test("the page opens from the settings, and goes back there", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  expect(shown("Who")).toEqual(few.people);
  expect(shown("Where")).toEqual(few.places);
  expect(shown("What happens")).toEqual(few.situations);
  screen.getByText("About {}");

  await user.click(button("← Back"));
  button("API key");
});

test("an idea is added at the end, and shown in an example", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  expect(screen.getAllByRole<HTMLButtonElement>("button", { name: "Add" })[1].disabled).toBe(true);
  await user.type(field("New idea for “Where”"), "on the moon{Enter}");
  await settle();

  expect(shown("Where")).toEqual(["in a taxi", "on the moon"]);
  expect(calls("save_ideas")).toEqual([
    { ideas: { ...few, places: ["in a taxi", "on the moon"] } },
  ]);
  expect(field("New idea for “Where”").value).toBe("");
  screen.getByText('About {"place":"on the moon"}');
});

test("an idea that is refused stays in the box, with the reason", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.type(field("New idea for “Who”"), "a cat{Enter}");
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("Already in this list.");
  expect(field("New idea for “Who”").value).toBe("a cat");
  expect(shown("Who")).toEqual(few.people);
});

test("an idea is edited in its place, and keeps the focus after Enter", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.clear(field("Edit “a doctor”"));
  await user.type(field("Edit “a doctor”"), "a nurse{Enter}");
  await settle();

  expect(shown("Who")).toEqual(["a nurse", "a cat"]);
  expect(document.activeElement).toBe(field("Edit “a nurse”"));
  await user.tab();
  await settle();
  expect(calls("save_ideas")).toHaveLength(1);
});

test("leaving an idea saves it too, but not if nothing changed", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(field("Edit “a cat”"));
  await user.click(field("Edit “a doctor”"));
  await settle();
  expect(calls("save_ideas")).toEqual([]);

  await user.type(field("Edit “a doctor”"), " on holiday");
  await user.click(button("← Back"));
  await settle();
  expect(calls("save_ideas")).toEqual([
    { ideas: { ...few, people: ["a doctor on holiday", "a cat"] } },
  ]);
});

test("an edit that is refused says so, and Escape takes it back", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.clear(field("Edit “a doctor”"));
  await user.type(field("Edit “a doctor”"), "a cat{Enter}");
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("Not saved: Already in this list.");
  expect(field("Edit “a doctor”").value).toBe("a cat");

  await user.type(field("Edit “a doctor”"), "{Escape}");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(shown("Who")).toEqual(few.people);
});

test("a deleted idea can be brought back to its place", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Delete “a doctor”"));
  await settle();
  expect(shown("Who")).toEqual(["a cat"]);
  screen.getByText("Deleted “a doctor”.");

  await user.click(button("Undo"));
  await settle();
  expect(shown("Who")).toEqual(few.people);
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
});

test("undo is gone after another change, which it would take back too", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Delete “a doctor”"));
  await settle();
  await user.type(field("New idea for “Who”"), "a dog{Enter}");
  await settle();
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  expect(shown("Who")).toEqual(["a cat", "a dog"]);
});

/** Saves only when the test says so, like a slow disk. */
function slowBackend() {
  const backend = ideasBackend();
  const waiting: (() => void)[] = [];
  fakeBackend({
    ...backend,
    save_ideas: async (args) => {
      await new Promise<void>((resolve) => waiting.push(resolve));
      return backend.save_ideas(args);
    },
  });
  return async () => {
    for (let i = 0; i < 5; i++) {
      waiting.splice(0).forEach((resolve) => resolve());
      await settle();
    }
  };
}

test("an idea with an unsaved edit can be deleted", async () => {
  const finish = slowBackend();
  const user = await openIdeas();
  await user.type(field("Edit “a doctor”"), " x");
  await user.click(button("Delete “a doctor”"));
  await finish();
  expect(shown("Who")).toEqual(["a cat"]);
  screen.getByText("Deleted “a doctor x”.");

  await user.click(button("Undo"));
  await finish();
  expect(shown("Who")).toEqual(["a doctor x", "a cat"]);
});

test("a row stays in place when its edit is saved, so that a click on it isn't lost", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  const remove = button("Delete “a doctor”");
  await user.type(field("Edit “a doctor”"), " x");
  await user.tab();
  await settle();
  expect(remove.isConnected).toBe(true);
  expect(document.activeElement).toBe(remove);
});

test("undo doesn't take back an edit that is still being saved", async () => {
  const finish = slowBackend();
  const user = await openIdeas();
  await user.click(button("Delete “a cat”"));
  await finish();
  await user.type(field("Edit “a doctor”"), " x");
  await user.click(button("Undo"));
  await finish();
  expect(shown("Who")).toEqual(["a doctor x"]);
  expect(screen.queryByText("Undone.")).toBeNull();
});

test("the last idea of a list stays", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Delete “in a taxi”"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("at least one idea");
  expect(shown("Where")).toEqual(few.places);

  // The reason goes away once it no longer holds.
  await user.type(field("New idea for “Where”"), "on the moon{Enter}");
  await settle();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the originals can be added back", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Add back the originals"));
  await settle();
  expect(shown("Who")).toEqual([...few.people, "a waiter"]);
  screen.getByText("Added 1 idea back.");

  await user.click(button("Undo"));
  await settle();
  expect(shown("Who")).toEqual(few.people);
});

test("ideas that can't be read are only replaced when asked", async () => {
  const calls = fakeBackend({
    ...ideasBackend(),
    get_ideas: () => {
      throw "Couldn’t read your story ideas: it is damaged";
    },
  });
  const user = await openIdeas();
  expect(screen.getByRole("alert").textContent).toContain("it is damaged");
  expect(screen.queryByRole("list")).toBeNull();
  expect(calls("start_ideas_over")).toEqual([]);

  await user.click(button("Start over with the originals"));
  await settle();
  expect(screen.queryByRole("alert")).toBeNull();
  expect(shown("Who")).toContain("a waiter");
});
