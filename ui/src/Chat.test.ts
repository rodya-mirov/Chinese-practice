import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import App from "./App.svelte";
import { fakeBackend, later, settle } from "./testing/backend";

const messageBox = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Your message" });
const story = (title: string) => ({ id: title, title, text: "从前……" });

/** Through the launch screen, as a user would, because leaving the chat is part of the tests. */
async function openChat() {
  const user = userEvent.setup();
  render(App);
  await user.click(screen.getByRole("button", { name: "Get story" }));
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

test("more clicks while a message is being taken back do nothing", async () => {
  const taken = later();
  const calls = fakeBackend({
    send_message: () => {
      throw "declined";
    },
    take_back: () => taken.promise,
  });
  const user = await openChat();
  await screen.findByRole("heading", { name: "小猫" });
  await user.type(messageBox(), "你好{Enter}");
  const edit = await screen.findByRole("button", { name: "Edit message" });
  await user.dblClick(edit);
  await user.click(screen.getByRole("button", { name: "Try again" }));

  taken.resolve(undefined);

  await waitFor(() => expect(messageBox().value).toBe("你好"));
  expect(calls("take_back")).toHaveLength(1);
  expect(calls("retry")).toHaveLength(0);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a story that arrives after leaving is dropped", async () => {
  const first = later();
  const stories = [first.promise, story("第二个")];
  fakeBackend({ get_story: () => stories.shift() });
  const user = await openChat();
  await user.click(screen.getByRole("button", { name: "← Back" }));
  await user.click(screen.getByRole("button", { name: "Get story" }));
  await screen.findByRole("heading", { name: "第二个" });

  first.resolve(story("第一个"));
  await settle();

  expect(screen.getAllByRole("heading").map((heading) => heading.textContent)).toEqual(["第二个"]);
});

test.each(["arrives", "fails"])("a reply that %s after leaving is dropped", async (how) => {
  const reply = later();
  fakeBackend({ send_message: () => reply.promise });
  const user = await openChat();
  await screen.findByRole("heading", { name: "小猫" });
  await user.type(messageBox(), "你好{Enter}");
  await user.click(screen.getByRole("button", { name: "← Back" }));
  await user.click(screen.getByRole("button", { name: "Get story" }));
  await screen.findByRole("heading", { name: "小猫" });

  if (how === "arrives") reply.resolve("Too late");
  else reply.reject("Too late");
  await settle();

  expect(document.body.textContent).not.toContain("Too late");
  expect(screen.queryByRole("alert")).toBeNull();
});
