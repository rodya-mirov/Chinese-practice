import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import App from "./App.svelte";
import { chat, fakeBackend, later, newStory, settle } from "./testing/backend";

const messageBox = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Your message" });

async function openChat() {
  const user = userEvent.setup();
  render(App);
  await newStory(user);
  return user;
}

test("sending a message shows the reply", async () => {
  const calls = fakeBackend({ send_message: () => "It means a small cat." });
  const user = await openChat();
  await screen.findByRole("heading", { name: "小猫" });

  await user.type(messageBox(), "What is 小猫?{Enter}");

  await screen.findByText("It means a small cat.");
  screen.getByText("What is 小猫?");
  expect(calls("send_message")).toEqual([{ chat: "cat", text: "What is 小猫?" }]);
  expect(messageBox().value).toBe("");
});

test("trying again after a failure asks for the same reply", async () => {
  const calls = fakeBackend({
    send_message: () => {
      throw "no connection";
    },
    retry: () => "Hello!",
  });
  const user = await openChat();
  await screen.findByRole("heading", { name: "小猫" });
  await user.type(messageBox(), "你好{Enter}");
  expect((await screen.findByRole("alert")).textContent).toContain("no connection");

  await user.click(screen.getByRole("button", { name: "Try again" }));

  await screen.findByText("Hello!");
  expect(calls("send_message")).toHaveLength(1);
  expect(calls("retry")).toEqual([{ chat: "cat" }]);
  expect(screen.getAllByText("你好")).toHaveLength(1);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a failed message can be edited", async () => {
  const calls = fakeBackend({
    send_message: () => {
      throw "declined";
    },
    take_back: () => {},
  });
  const user = await openChat();
  await screen.findByRole("heading", { name: "小猫" });
  await user.type(messageBox(), "你好{Enter}");

  await user.click(await screen.findByRole("button", { name: "Edit message" }));

  await waitFor(() => expect(messageBox().value).toBe("你好"));
  expect(calls("take_back")).toEqual([{ chat: "cat" }]);
  expect(document.activeElement).toBe(messageBox());
  // Only in the box now, and no longer in the conversation.
  expect(screen.getByRole("log").textContent).not.toContain("你好");
  expect(screen.queryByRole("alert")).toBeNull();
});

test.each(["arrives", "fails"])("a reply that %s after leaving stays with its chat", async (how) => {
  const reply = later();
  const stories = [chat("第一个"), chat("第二个")];
  fakeBackend({
    get_story: () => stories.shift(),
    list_chats: () => [
      { date: "2026-01-02", chats: ["第二个", "第一个"].map((id) => ({ id, title: id })) },
    ],
    send_message: () => reply.promise,
  });
  const user = await openChat();
  await screen.findByRole("heading", { name: "第一个" });
  await user.type(messageBox(), "你好{Enter}");
  await newStory(user);
  await screen.findByRole("heading", { name: "第二个" });

  if (how === "arrives") reply.resolve("A late reply");
  else reply.reject("A late reply");
  await settle();
  expect(document.body.textContent).not.toContain("A late reply");
  expect(screen.queryByRole("alert")).toBeNull();

  await user.click(screen.getByRole("button", { name: "第一个" }));
  expect(screen.getByRole("log").textContent).toContain("你好");
  if (how === "arrives") within(screen.getByRole("log")).getByText("A late reply");
  else expect(screen.getByRole("alert").textContent).toContain("A late reply");
});
