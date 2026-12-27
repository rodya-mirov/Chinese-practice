import { fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { SavedWord } from "./api";
import App from "./App.svelte";
import { chat, fakeBackend, later, settle } from "./testing/backend";

const word = (simplified: string, pinyin: string, meaning: string): SavedWord => ({
  simplified,
  traditional: simplified,
  pinyin,
  meaning,
  ignored: false,
  state: "new",
  due: null,
});

const cards = [word("猫", "māo", "cat"), word("狗", "gǒu", "dog")];
const backend = {
  list_chats: () => [{ date: "2025-12-24", chats: ["旧的", "别的"].map((id) => ({ id, title: id })) }],
  open_chat: ({ id }: { id: string }) => chat(id),
  get_practice: () => ({ cards, others: [] }),
  grade_word: () => null,
};

const button = (name: string) => screen.getByRole("button", { name });
const show = "Show pinyin and meaning";

async function practise() {
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("旧的"));
  await settle();
  await user.click(button("Mark practice"));
  await settle();
  return user;
}

test("goes through the words one by one", async () => {
  const calls = fakeBackend(backend);
  const user = await practise();
  expect(calls("get_practice")).toEqual([{ chat: "旧的" }]);
  screen.getByRole("heading", { name: "猫" });
  screen.getByText("1 of 2");
  expect(screen.queryByText("cat")).toBeNull();
  expect(screen.queryByRole("button", { name: "Good" })).toBeNull();

  await user.click(button(show));
  screen.getByText("māo");
  screen.getByText("cat");
  await user.click(button("Again"));
  await settle();

  // Each word comes once, also after "again".
  screen.getByRole("heading", { name: "狗" });
  expect(screen.queryByText("dog")).toBeNull();
  await user.click(button(show));
  await user.click(button("Easy"));
  await settle();
  screen.getByText("Done. You practised 2 words.");
  expect(calls("grade_word")).toMatchObject([
    { word: "猫", grade: "again" },
    { word: "狗", grade: "easy" },
  ]);
  const [{ tookMs }] = calls("grade_word") as { tookMs: number }[];
  expect(Number.isInteger(tookMs) && tookMs >= 0).toBe(true);

  await user.click(button("← Back to the story"));
  screen.getByRole("textbox", { name: "Your message" });
});

test("works with the keyboard", async () => {
  const calls = fakeBackend(backend);
  const user = await practise();
  // A grade means nothing before the answer is shown.
  await user.keyboard("1");
  await settle();
  expect(calls("grade_word")).toEqual([]);

  await user.keyboard("{Enter}");
  await user.keyboard("2");
  await settle();
  await user.keyboard("{Enter}");
  await user.keyboard("{Enter}");
  await settle();
  expect(calls("grade_word")).toMatchObject([{ grade: "hard" }, { grade: "good" }]);
});

test("holding a key down doesn't go through the cards", async () => {
  fakeBackend(backend);
  await practise();
  const held = await fireEvent.keyDown(button(show), { key: "Enter", repeat: true });
  expect(held).toBe(false);
});

test("an answer that can't be saved can be given again", async () => {
  const answers = [
    () => {
      throw "disk full";
    },
    () => null,
  ];
  fakeBackend({ ...backend, grade_word: () => answers.shift()!() });
  const user = await practise();
  await user.click(button(show));
  await user.click(button("Good"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("disk full");
  screen.getByRole("heading", { name: "猫" });

  await user.click(button("Good"));
  await settle();
  screen.getByRole("heading", { name: "狗" });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("two quick answers count once", async () => {
  const saved = later();
  const calls = fakeBackend({ ...backend, grade_word: () => saved.promise });
  const user = await practise();
  await user.click(button(show));
  await user.keyboard("33");
  expect(calls("grade_word")).toHaveLength(1);
  saved.resolve(null);
  await settle();
  screen.getByRole("heading", { name: "狗" });
});

test("a chat with nothing to practise says so", async () => {
  fakeBackend({ ...backend, get_practice: () => ({ cards: [], others: [] }) });
  await practise();
  screen.getByText("None of this chat’s words are up for review.");
});

test("a failure to find the words can be tried again", async () => {
  const answers = [
    () => {
      throw "no internet";
    },
    () => ({ cards, others: [] }),
  ];
  fakeBackend({ ...backend, get_practice: () => answers.shift()!() });
  const user = await practise();
  expect(screen.getByRole("alert").textContent).toContain("no internet");
  await user.click(button("Try again"));
  await settle();
  screen.getByRole("heading", { name: "猫" });
});

test("another chat opens to its text, and so does this one again", async () => {
  fakeBackend(backend);
  const user = await practise();
  await user.click(button("别的"));
  await settle();
  button("Mark practice");
  await user.click(button("旧的"));
  await settle();
  button("Mark practice");
});

const others = [
  { simplified: "就", traditional: "就", pinyin: "jiù", meaning: "then; just" },
  { simplified: "大伟", traditional: "大偉", pinyin: "Dà wěi", meaning: "David" },
];

test("after the cards, words outside the vocabulary can be added", async () => {
  const calls = fakeBackend({
    ...backend,
    get_practice: () => ({ cards: cards.slice(1), others }),
    add_word: () => null,
  });
  const user = await practise();
  expect(screen.queryByText("Not in your vocabulary")).toBeNull();
  await user.click(button(show));
  await user.click(button("Good"));
  await settle();

  screen.getByText("Done. You practised 1 word.");
  screen.getByText("jiù");
  screen.getByText("then; just");
  await user.click(button("Add 就"));
  await settle();
  await user.click(button("Added 就"));
  await user.click(button("Finish"));

  // The other one was skipped, and nothing is said about it.
  expect(calls("add_word")).toEqual([{ word: "就" }]);
  button("Mark practice");
});

test("without cards, the other words are there at once", async () => {
  fakeBackend({ ...backend, get_practice: () => ({ cards: [], others }) });
  await practise();
  screen.getByText("None of this chat’s words are up for review.");
  button("Add 大伟");
});

test("a word that can't be added can be tried again", async () => {
  const answers = [
    () => {
      throw "disk full";
    },
    () => null,
  ];
  fakeBackend({
    ...backend,
    get_practice: () => ({ cards: [], others }),
    add_word: () => answers.shift()!(),
  });
  const user = await practise();
  await user.click(button("Add 就"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("disk full");
  await user.click(button("Add 就"));
  await settle();
  button("Added 就");
  expect(screen.queryByRole("alert")).toBeNull();
});
