import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { Chat } from "./api";
import App from "./App.svelte";
import { chat, fakeBackend, later, newStory, setNarrow, settle } from "./testing/backend";

const saved: Record<string, Chat> = {
  新的: chat("新的"),
  旧的: chat("旧的", {
    messages: [
      { sender: "user", text: "What is 旧?" },
      { sender: "app", text: "It means old." },
    ],
  }),
  没回: chat("没回", { messages: [{ sender: "user", text: "Hello?" }], unanswered: true }),
};
const listed = (id: string) => ({ id, title: id });
const days = [
  { date: "2025-12-24", chats: [listed("新的"), listed("旧的")] },
  { date: "2025-12-23", chats: [listed("没回")] },
];
const history = {
  list_chats: () => days,
  open_chat: ({ id }: { id: string }) => saved[id],
};

const messageBox = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Your message" });
const sidebar = () => screen.getByRole("navigation", { name: "Stories" });
const button = (name: string) => screen.getByRole("button", { name });
const title = () => screen.getByRole("heading", { level: 1 }).textContent;

async function openApp() {
  const user = userEvent.setup();
  render(App);
  await settle();
  return user;
}

test("the app opens to a placeholder, and asks for no story", async () => {
  const calls = fakeBackend(history);
  const user = await openApp();
  expect(title()).toBe("Chinese Practice");
  expect(screen.queryByRole("log")).toBeNull();
  screen.getByRole("combobox", { name: "Model" });
  expect(calls("get_story")).toHaveLength(0);

  await user.click(within(screen.getByRole("main")).getByRole("button", { name: "New story" }));

  expect(await screen.findByRole("heading", { name: "小猫" })).toBeTruthy();
  expect(calls("get_story")).toHaveLength(1);
});

test("chats are listed by day, in the order given", async () => {
  fakeBackend(history);
  await openApp();
  const names = within(sidebar()).getAllByRole("button").map((b) => b.textContent!.trim());
  const first = names.indexOf("Wed, Dec 24, 2025");
  expect(names.slice(first, first + 5)).toEqual([
    "Wed, Dec 24, 2025",
    "新的",
    "旧的",
    "Tue, Dec 23, 2025",
    "没回",
  ]);
});

test("opening a chat shows all of it, ready to continue", async () => {
  const calls = fakeBackend({ ...history, send_message: () => "Go on." });
  const user = await openApp();
  await user.click(button("旧的"));
  await settle();

  expect(title()).toBe("旧的");
  within(screen.getByRole("log")).getByText("It means old.");
  expect(button("旧的").getAttribute("aria-current")).toBe("true");
  expect(button("新的").getAttribute("aria-current")).toBeNull();

  await user.type(messageBox(), "再见{Enter}");
  await screen.findByText("Go on.");
  expect(calls("send_message")).toEqual([{ chat: "旧的", text: "再见" }]);
  expect(calls("get_story")).toHaveLength(0);
});

test("a chat whose last message got no reply offers to try again or edit", async () => {
  fakeBackend({ ...history, retry: () => "Hello!" });
  const user = await openApp();
  await user.click(button("没回"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("never got a reply");
  button("Edit message");

  await user.click(button("Try again"));

  await screen.findByText("Hello!");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a slow chat doesn't replace the one chosen after it", async () => {
  const slow = later();
  fakeBackend({ ...history, open_chat: ({ id }) => (id === "旧的" ? slow.promise : saved[id]) });
  const user = await openApp();
  await user.click(button("旧的"));
  await user.click(button("新的"));
  slow.resolve(saved["旧的"]);
  await settle();
  expect(title()).toBe("新的");
});

test("a chat that can't be opened says why", async () => {
  fakeBackend({
    ...history,
    open_chat: () => {
      throw "damaged";
    },
  });
  const user = await openApp();
  await user.click(button("旧的"));
  expect((await screen.findByRole("alert")).textContent).toContain("damaged");
});

test("a day can be collapsed and expanded", async () => {
  fakeBackend(history);
  const user = await openApp();
  const day = button("Wed, Dec 24, 2025");
  expect(day.getAttribute("aria-expanded")).toBe("true");

  await user.click(day);
  expect(day.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByRole("button", { name: "旧的" })).toBeNull();
  button("没回");

  await user.click(day);
  button("旧的");
});

test("a story that arrives after moving on is listed, but not opened", async () => {
  const story = later();
  let all = days;
  const calls = fakeBackend({ ...history, get_story: () => story.promise, list_chats: () => all });
  const user = await openApp();
  await newStory(user);
  button("Writing a story…");
  expect(within(sidebar()).getByRole<HTMLButtonElement>("button", { name: "New story" }).disabled).toBe(
    true,
  );
  await user.click(button("旧的"));
  await settle();
  await user.type(messageBox(), "half a thought");

  all = [{ date: "2025-12-25", chats: [listed("刚来")] }, ...days];
  story.resolve(chat("刚来"));
  await settle();

  expect(title()).toBe("旧的");
  expect(messageBox().value).toBe("half a thought");
  expect(screen.queryByRole("button", { name: "Writing a story…" })).toBeNull();
  await user.click(button("刚来"));
  expect(title()).toBe("刚来");
  // It was already here, so there is nothing to read from disk.
  expect(calls("open_chat")).toEqual([{ id: "旧的" }]);
});

test("a story that has arrived can't be waited for while the list is read", async () => {
  const story = later();
  let list: unknown = days;
  fakeBackend({ ...history, get_story: () => story.promise, list_chats: () => list });
  const user = await openApp();
  await newStory(user);
  await user.click(button("旧的"));
  list = later().promise;
  story.resolve(chat("刚来"));
  await settle();
  expect(screen.queryByRole("button", { name: "Writing a story…" })).toBeNull();
});

test("a story that fails after moving on can be tried again from the sidebar", async () => {
  const story = later();
  const answers: unknown[] = [story.promise, chat("好了")];
  fakeBackend({ ...history, get_story: () => answers.shift() });
  const user = await openApp();
  await newStory(user);
  await user.click(button("旧的"));
  story.reject("no connection");
  await settle();
  expect(title()).toBe("旧的");

  await user.click(button("Couldn’t get a new story"));
  expect(screen.getByRole("alert").textContent).toContain("no connection");
  await user.click(within(sidebar()).getByRole("button", { name: "Try again" }));

  await screen.findByRole("heading", { name: "好了" });
  expect(screen.queryByRole("button", { name: "Couldn’t get a new story" })).toBeNull();
});

test("unsent text stays with its chat", async () => {
  fakeBackend(history);
  const user = await openApp();
  await user.click(button("旧的"));
  await settle();
  await user.type(messageBox(), "later");
  await user.click(button("新的"));
  await settle();
  expect(messageBox().value).toBe("");
  await user.click(button("旧的"));
  expect(messageBox().value).toBe("later");
});

test("leaving for Settings and coming back shows the same chat, with what came meanwhile", async () => {
  const reply = later();
  fakeBackend({
    ...history,
    send_message: () => reply.promise,
    get_language_data: () => ({ state: "ready" }),
  });
  const user = await openApp();
  await user.click(button("旧的"));
  await settle();
  await user.type(messageBox(), "你好{Enter}");
  await user.click(button("Settings"));
  expect(screen.queryByRole("log")).toBeNull();
  reply.resolve("While you were away");
  await settle();

  await user.click(button("← Back"));

  expect(title()).toBe("旧的");
  screen.getByText("While you were away");
});

test("hiding the sidebar leaves the buttons that are always needed", async () => {
  const calls = fakeBackend({ ...history, quit: () => {} });
  const user = await openApp();
  await user.click(button("Hide sidebar"));

  expect(screen.queryByRole("button", { name: "旧的" })).toBeNull();
  expect(document.activeElement).toBe(button("Show sidebar"));
  button("Settings");
  await user.click(button("Quit"));
  expect(calls("quit")).toHaveLength(1);

  await user.click(button("Show sidebar"));
  button("旧的");
  expect(document.activeElement).toBe(button("Hide sidebar"));
});

test("in a narrow window the sidebar opens over the text, and closes after a choice", async () => {
  setNarrow(true);
  fakeBackend(history);
  const user = await openApp();
  expect(screen.queryByRole("navigation", { name: "Stories" })).toBeNull();

  await user.click(button("Show sidebar"));
  sidebar();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("navigation", { name: "Stories" })).toBeNull();

  await user.click(button("Show sidebar"));
  await user.click(button("旧的"));
  await settle();
  expect(screen.queryByRole("navigation", { name: "Stories" })).toBeNull();
  expect(title()).toBe("旧的");
  expect(document.activeElement).toBe(messageBox());

  // The chat that is already shown.
  await user.click(button("Show sidebar"));
  await user.click(button("旧的"));
  expect(document.activeElement).toBe(messageBox());
});

test("a list that can't be read says why, and can be tried again", async () => {
  let broken = true;
  fakeBackend({
    ...history,
    list_chats: () => {
      if (broken) throw "no permission";
      return days;
    },
  });
  const user = await openApp();
  expect(within(sidebar()).getByRole("alert").textContent).toContain("no permission");
  broken = false;
  await user.click(button("Try again"));
  await settle();
  button("旧的");
  expect(screen.queryByRole("alert")).toBeNull();
});
