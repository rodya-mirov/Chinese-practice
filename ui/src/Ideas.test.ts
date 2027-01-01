import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { GivenIdeas, Pack } from "./api";
import App from "./App.svelte";
import { fakeBackend, settle } from "./testing/backend";

const few = {
  people: ["a doctor", "a cat"],
  places: ["in a taxi"],
  situations: ["someone finds a note", "a small lie gets bigger"],
};

const first: Pack[] = [
  { id: "default", name: "Default", ...few },
  { id: "mine", name: "Mine", people: ["a bride"], places: ["in church"], situations: ["it rains"] },
];
const travel: Pack = { id: "travel", name: "Travel", people: ["a guide"], places: [], situations: [] };

const texts = ({ people, places, situations }: Pack) => [people, places, situations];

/** Keeps the ideas, and refuses what the real one refuses in these tests. */
function ideasBackend() {
  let saved = first;
  return {
    get_language_data: () => ({ state: "ready" }),
    get_ideas: () => saved,
    get_original_ideas: () => [first[0], travel],
    save_ideas: ({ packs }: { packs: Pack[] }) => {
      if (new Set(packs.map(({ name }) => name)).size < packs.length) throw "Same name.";
      for (const pack of packs) {
        const old = saved.find(({ id }) => id === pack.id);
        texts(pack).forEach((list, i) => {
          if (list.length === 0 && old && texts(old)[i].length) throw "Each list needs at least one idea.";
          if (new Set(list).size < list.length) throw "Already in this list.";
        });
      }
      return (saved = packs);
    },
    create_pack: ({ name }: { name: string }) =>
      (saved = [...saved, { id: `id of ${name}`, name, people: [], places: [], situations: [] }]),
    add_original_ideas: ({ pack }: { pack: string }) =>
      (saved =
        pack === "travel"
          ? [...saved, travel]
          : saved.map((p) => (p.id === pack ? { ...p, people: [...p.people, "a waiter"] } : p))),
    start_ideas_over: () => (saved = [{ ...first[0], people: ["a waiter"] }]),
    get_idea_example: ({ pack, given }: { pack: string; given: GivenIdeas }) => {
      const found = saved.find(({ id }) => id === pack)!;
      return texts(found).every((list) => list.length)
        ? `${found.name}: about ${JSON.stringify(given)}`
        : null;
    },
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
  screen.getByText("Default: about {}");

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
    { packs: [{ ...first[0], places: ["in a taxi", "on the moon"] }, first[1]] },
  ]);
  expect(field("New idea for “Where”").value).toBe("");
  screen.getByText('Default: about {"place":"on the moon"}');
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
    { packs: [{ ...first[0], people: ["a doctor on holiday", "a cat"] }, first[1]] },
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

const select = () => screen.getByRole<HTMLSelectElement>("combobox", { name: "Pack" });
const packNames = () => within(select()).getAllByRole("option").map((option) => option.textContent);

test("each pack has its own ideas", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.selectOptions(select(), "Mine");
  await settle();
  expect(shown("Who")).toEqual(["a bride"]);
  screen.getByText("Mine: about {}");
  // It didn't come with the app.
  expect(screen.queryByRole("button", { name: "Add back the originals" })).toBeNull();

  await user.type(field("New idea for “Who”"), "a groom{Enter}");
  await settle();
  expect(calls("save_ideas")).toEqual([
    { packs: [first[0], { ...first[1], people: ["a bride", "a groom"] }] },
  ]);
  await user.selectOptions(select(), "Default");
  expect(shown("Who")).toEqual(few.people);
});

test("an idea that was being edited is saved in its own pack", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.type(field("Edit “a doctor”"), " x");
  await user.selectOptions(select(), "Mine");
  await settle();
  expect(calls("save_ideas")).toEqual([
    { packs: [{ ...first[0], people: ["a doctor x", "a cat"] }, first[1]] },
  ]);
  expect(shown("Who")).toEqual(["a bride"]);
});

test("a new pack is shown, and says what it needs", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("New pack"));
  await user.keyboard("Marriage{Enter}");
  await settle();

  expect(packNames()).toEqual(["Default", "Mine", "Marriage"]);
  expect(select().value).toBe("id of Marriage");
  screen.getByText(/once each list has an idea/);
  for (const [list, idea] of [["Who", "a bride"], ["Where", "at home"], ["What happens", "it rains"]]) {
    await user.type(field(`New idea for “${list}”`), `${idea}{Enter}`);
    await settle();
  }
  screen.getByText('Marriage: about {"situation":"it rains"}');
});

test("a pack is renamed, but not to the name of another", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Rename"));
  const name = field("New name of the pack");
  expect([name.value, document.activeElement]).toEqual(["Default", name]);
  await user.clear(name);
  await user.type(name, "Mine{Enter}");
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("Same name.");

  await user.type(name, " too{Enter}");
  await settle();
  expect(packNames()).toEqual(["Mine too", "Mine"]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a deleted pack can be brought back", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.selectOptions(select(), "Mine");
  await user.click(button("Delete pack…"));
  await user.click(button("Delete “Mine”"));
  await settle();
  expect(packNames()).toEqual(["Default"]);
  expect(shown("Who")).toEqual(few.people);

  await user.click(button("Undo"));
  await settle();
  expect(packNames()).toEqual(["Default", "Mine"]);
  expect(shown("Who")).toEqual(["a bride"]);
});

test("a pack that came with the app can be added back whole", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Add back the pack “Travel”"));
  await settle();
  expect(select().value).toBe("travel");
  expect(shown("Who")).toEqual(["a guide"]);
  expect(screen.queryByRole("button", { name: "Add back the pack “Travel”" })).toBeNull();
});

test("a pack is only deleted once that is confirmed", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.selectOptions(select(), "Mine");
  const question = () => screen.queryByRole("group", { name: "Delete this pack?" });
  await user.click(button("Delete pack…"));
  expect(question()!.textContent).toContain("Delete the pack “Mine”, with its 3 ideas?");
  // So that Enter doesn't confirm it by accident.
  expect(document.activeElement).toBe(question());

  await user.click(button("Cancel"));
  expect(question()).toBeNull();
  expect(document.activeElement).toBe(button("Delete pack…"));
  await user.keyboard("{Enter}{Escape}");
  expect(question()).toBeNull();
  // It is about the pack that is shown.
  await user.dblClick(button("Delete pack…"));
  expect(question()).not.toBeNull();
  await user.selectOptions(select(), "Default");
  expect(question()).toBeNull();
  await settle();
  expect(calls("save_ideas")).toEqual([]);
  expect(packNames()).toEqual(["Default", "Mine"]);
});

test("confirming twice by accident deletes only one pack", async () => {
  const calls = fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.selectOptions(select(), "Mine");
  await user.click(button("Delete pack…"));
  const confirm = button("Delete “Mine”");
  confirm.click();
  confirm.click();
  await settle();
  expect(calls("save_ideas")).toHaveLength(1);
  expect(packNames()).toEqual(["Default"]);
  expect(document.activeElement).toBe(button("Undo"));

  await user.click(button("Undo"));
  await settle();
  expect(packNames()).toEqual(["Default", "Mine"]);
});

test("renaming a pack and deleting it aren't open together", async () => {
  fakeBackend(ideasBackend());
  const user = await openIdeas();
  await user.click(button("Rename"));
  await user.click(button("Delete pack…"));
  expect(screen.queryByRole("textbox", { name: "New name of the pack" })).toBeNull();
  await user.click(button("Rename"));
  expect(screen.queryByRole("group", { name: "Delete this pack?" })).toBeNull();
  field("New name of the pack");
});
