import { fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { Origin } from "./api";
import App from "./App.svelte";
import { chat, fakeBackend, setNarrow, settle } from "./testing/backend";

const origin: Origin = {
  at: "2026-12-31T12:00:00Z",
  model: "Claude Haiku",
  dialect: "Standard Mandarin",
  vocabulary: "HSK 1",
  grammar: "Beginner",
  words: ["猫", "狗"],
  construction: { pattern: "就是…也…", sentence: "就是下雨，我也去。" },
  premise: { person: "a waiter", place: "in a taxi", situation: "someone finds a note", pack: "Travel" },
  custom_premise: null,
  prompt: {
    system: "You talk about stories.",
    request: "Please write a story.",
    title_description: "A title",
    text_description: "A story",
    construction_description: "The sentence",
  },
};

const listed = (id: string) => ({ id, title: id, practised: false });
const saved = {
  list_chats: () => [{ date: "2025-12-24", chats: [listed("新的"), listed("旧的")] }],
  open_chat: ({ id }: { id: string }) => chat(id),
  get_origin: ({ chat }: { chat: string }) =>
    chat === "新的" ? origin : { ...origin, words: [], construction: null, premise: null, prompt: null },
};

const button = (name: string) => screen.getByRole("button", { name });
const title = () => screen.getByRole("heading", { level: 1 }).textContent;

async function openApp() {
  const user = userEvent.setup();
  render(App);
  await settle();
  return user;
}

async function rightClick(id: string) {
  await fireEvent.contextMenu(button(id));
  return screen.getByRole("menuitem", { name: "How this was made" });
}

test("a right-click on a story leads to how it was made, and back to the story", async () => {
  const calls = fakeBackend(saved);
  const user = await openApp();
  await user.click(await rightClick("新的"));
  await settle();

  expect(screen.queryByRole("menu")).toBeNull();
  expect(calls("get_origin")).toEqual([{ chat: "新的" }]);
  expect(title()).toBe("How 新的 was made");
  for (const text of ["a waiter", "in a taxi", "someone finds a note", "猫、狗", "Claude Haiku", "Travel", "就是…也…", "就是下雨，我也去。"]) {
    screen.getByText(text);
  }
  screen.getByText("You talk about stories.");
  screen.getByText("Please write a story.");
  screen.getByText("The sentence");

  await user.click(button("← Back to the story"));
  expect(title()).toBe("新的");
});

test("a construction that the story doesn't use is marked as such", async () => {
  const construction = { pattern: "就是…也…", sentence: null };
  fakeBackend({ ...saved, get_origin: () => ({ ...origin, construction }) });
  const user = await openApp();
  await user.click(await rightClick("新的"));
  await screen.findByText("就是…也…");
  screen.getByText("Not found in the story");
});

test("an open story leads there too, and keeps what was typed", async () => {
  fakeBackend(saved);
  const user = await openApp();
  await user.click(button("新的"));
  await settle();
  expect(screen.queryByText("a waiter")).toBeNull();
  await user.type(screen.getByRole("textbox"), "你好");

  await user.click(button("How this was made"));
  await screen.findByText("a waiter");
  await user.click(button("← Back to the story"));

  expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe("你好");
});

test("a story from before this was kept says so", async () => {
  fakeBackend(saved);
  const user = await openApp();
  await user.click(await rightClick("旧的"));

  await screen.findByText(/from before the app kept/);
  screen.getByText("None");
  expect(screen.queryByText("Who")).toBeNull();
});

test("choosing the story in the list goes back to its text", async () => {
  fakeBackend(saved);
  const user = await openApp();
  await user.click(await rightClick("新的"));
  await settle();
  await user.click(button("新的"));
  expect(title()).toBe("新的");
});

test("the menu closes without doing anything", async () => {
  const calls = fakeBackend(saved);
  const user = await openApp();
  await rightClick("新的");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(button("新的"));

  await rightClick("新的");
  await user.click(screen.getByRole("heading", { level: 1 }));
  expect(screen.queryByRole("menu")).toBeNull();
  expect(calls("open_chat")).toEqual([]);
});

test("in a narrow window, the focus goes to the page each time", async () => {
  setNarrow(true);
  fakeBackend(saved);
  const user = await openApp();
  // The second time, the chat has been read already.
  for (let i = 0; i < 2; i++) {
    await user.click(button("Show sidebar"));
    await user.click(await rightClick("新的"));
    await settle();
    expect(document.activeElement).toBe(button("← Back to the story"));
    await user.click(button("← Back to the story"));
  }
});

test("a story from a custom prompt shows that", async () => {
  const custom = { ...origin, premise: null, custom_premise: "Two sisters open a bakery." };
  fakeBackend({ ...saved, get_origin: () => custom });
  const user = await openApp();
  await user.click(await rightClick("新的"));
  await settle();
  screen.getByText("Two sisters open a bakery.");
  expect(screen.queryByText("Who")).toBeNull();
});
