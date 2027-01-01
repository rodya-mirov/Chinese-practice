import { fireEvent, render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import App from "./App.svelte";
import { chat, fakeBackend, firstOptions, later, packs, settle } from "./testing/backend";

const saved = {
  list_chats: () => [{ date: "2025-12-24", chats: [{ id: "旧的", title: "旧的", practised: false }] }],
  open_chat: () => chat("旧的", { dialect: "东北话" }),
};

const button = (name: string) => screen.getByRole("button", { name });
const dialect = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });

async function openApp() {
  const user = userEvent.setup();
  const app = render(App);
  await settle();
  return { user, app };
}

test("a story is asked for with the options that are showing", async () => {
  const calls = fakeBackend({ get_story: () => chat("帽子", { dialect: "东北话" }) });
  const { user } = await openApp();
  expect(dialect("Standard Mandarin").checked).toBe(true);

  await user.click(dialect("东北话"));
  expect(calls("get_story")).toEqual([]);
  await user.click(button("Write story"));
  await settle();

  expect(calls("get_story")).toEqual([{ options: { ...firstOptions, dialect: "dongbei" } }]);
  within(screen.getByRole("log")).getByText("东北话");
});

test("the sidebar's button only goes to the options", async () => {
  const calls = fakeBackend(saved);
  const { user } = await openApp();
  await user.click(button("旧的"));
  await settle();
  expect(screen.queryByRole("radio")).toBeNull();

  await user.click(button("New story"));

  dialect("东北话");
  expect(calls("get_story")).toEqual([]);
});

test("during the wait, the sidebar's button goes back to it", async () => {
  const story = later();
  const calls = fakeBackend({ ...saved, get_story: () => story.promise });
  const { user } = await openApp();
  await user.click(button("Write story"));
  await user.click(button("旧的"));
  await settle();

  await user.click(button("New story"));

  expect(screen.getByRole("status").textContent).toContain("Writing a story…");
  expect(screen.queryByRole("button", { name: "Write story" })).toBeNull();
  story.resolve(chat("好了"));
  await screen.findByRole("heading", { name: "好了" });
  expect(calls("get_story")).toHaveLength(1);
});

test("a choice is remembered, and leaves a chat that is open alone", async () => {
  const calls = fakeBackend(saved);
  const { user, app } = await openApp();
  await user.click(dialect("东北话"));
  expect(calls("save_story_options")).toEqual([{ options: { ...firstOptions, dialect: "dongbei" } }]);
  app.unmount();

  const again = await openApp();
  expect(dialect("东北话").checked).toBe(true);
  await again.user.click(dialect("Standard Mandarin"));
  await again.user.click(button("旧的"));
  await settle();
  within(screen.getByRole("log")).getByText("东北话");
});

test("options can be chosen with the keyboard", async () => {
  const calls = fakeBackend();
  const { user } = await openApp();
  dialect("Standard Mandarin").focus();
  await user.keyboard("{ArrowRight}{Enter}");
  await settle();
  expect(calls("get_story")).toEqual([{ options: { ...firstOptions, dialect: "dongbei" } }]);
});

test("after a failure the options are still there, and can be changed", async () => {
  const answers = [
    () => {
      throw "no connection";
    },
    () => chat("好了"),
  ];
  const calls = fakeBackend({ get_story: () => answers.shift()!() });
  const { user } = await openApp();
  await user.click(dialect("东北话"));
  await user.click(button("Write story"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("no connection");
  expect(dialect("东北话").checked).toBe(true);

  await user.click(dialect("Standard Mandarin"));
  await user.click(button("Write story"));

  await screen.findByRole("heading", { name: "好了" });
  expect(calls("get_story")[1]).toEqual({ options: firstOptions });
});

test("a choice that can't be saved still counts", async () => {
  const calls = fakeBackend({
    save_story_options: () => {
      throw "disk full";
    },
  });
  const { user } = await openApp();
  await user.click(dialect("东北话"));
  expect((await screen.findByRole("alert")).textContent).toContain("disk full");
  await user.click(button("Write story"));
  await settle();
  expect(calls("get_story")).toEqual([{ options: { ...firstOptions, dialect: "dongbei" } }]);
});

test("the words up for review are counted again whenever the screen is shown", async () => {
  const counts = [
    { due: 1234, new: 5 },
    { due: 0, new: 4 },
    { due: 2, new: 4 },
  ];
  fakeBackend({ ...saved, get_up_for_review: () => counts.shift() });
  const { user } = await openApp();
  screen.getByText("Up for review: 1,234 due, 5 new");

  await user.click(button("旧的"));
  await settle();
  await user.click(button("New story"));
  await settle();
  screen.getByText("Up for review: 0 due, 4 new");

  window.dispatchEvent(new Event("focus"));
  await settle();
  screen.getByText("Up for review: 2 due, 4 new");
});

test("the words up for review are counted again every minute", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  try {
    const counts = [
      { due: 0, new: 4 },
      { due: 3, new: 4 },
    ];
    fakeBackend({ ...saved, get_up_for_review: () => counts.shift() });
    await openApp();
    screen.getByText("Up for review: 0 due, 4 new");
    vi.advanceTimersByTime(60_000);
    await settle();
    screen.getByText("Up for review: 3 due, 4 new");
  } finally {
    vi.useRealTimers();
  }
});

test("a story can be written when the words can't be counted", async () => {
  fakeBackend({
    get_up_for_review: () => {
      throw "locked";
    },
  });
  const { user } = await openApp();
  expect(screen.getByRole("alert").textContent).toContain("locked");
  await user.click(button("Write story"));
  await screen.findByRole("heading", { name: "小猫" });
});

test("the number of review words can be chosen, and is remembered", async () => {
  const calls = fakeBackend();
  const { user, app } = await openApp();
  const number = () => screen.getByRole<HTMLSelectElement>("combobox", { name: "Review words" });
  expect(number().value).toBe("5");
  expect([...number().options].map((option) => option.value)).toEqual(
    Array.from({ length: 11 }, (_, count) => String(count)),
  );

  await user.selectOptions(number(), "0");
  app.unmount();
  const again = await openApp();
  expect(number().value).toBe("0");
  await again.user.click(button("Write story"));
  await settle();
  expect(calls("get_story")).toEqual([{ options: { ...firstOptions, review_words: 0 } }]);
});

test("the levels are remembered, and each choice says what it does", async () => {
  const calls = fakeBackend();
  const { user, app } = await openApp();
  const level = (group: string, name: string) =>
    within(screen.getByRole("group", { name: group })).getByRole<HTMLInputElement>("radio", { name });
  expect(level("Vocabulary", "HSK 1").checked).toBe(true);
  expect(level("Grammar", "Beginner").checked).toBe(true);
  screen.getByText("About 300 words.");
  screen.getByText("Short sentences.");
  screen.getByTitle("Any sentences.");

  // The same name in both groups, which mustn't affect each other.
  await user.click(level("Vocabulary", "No restrictions"));
  expect(level("Grammar", "Beginner").checked).toBe(true);
  await user.click(level("Grammar", "No restrictions"));
  screen.getByText("Any words.");
  screen.getByText("Any sentences.");
  expect(screen.queryByText("Short sentences.")).toBeNull();
  app.unmount();

  const again = await openApp();
  expect(level("Vocabulary", "No restrictions").checked).toBe(true);
  expect(level("Grammar", "No restrictions").checked).toBe(true);
  await again.user.click(button("Write story"));
  await settle();
  expect(calls("get_story")).toEqual([
    { options: { ...firstOptions, vocabulary: "unrestricted", grammar: "unrestricted" } },
  ]);
});

test("a story draws from the pack that is chosen", async () => {
  const calls = fakeBackend();
  const { user } = await openApp();
  expect(dialect("Default").checked).toBe(true);
  expect(dialect("Marriage").disabled).toBe(true);

  await user.click(dialect("Travel"));
  expect(calls("save_story_options")).toEqual([{ options: { ...firstOptions, pack: "travel" } }]);
  await user.click(button("Write story"));
  await settle();
  expect(calls("get_story")).toEqual([{ options: { ...firstOptions, pack: "travel" } }]);
});

test("coming back finds changed packs, and keeps the other choices", async () => {
  let current = packs;
  fakeBackend({
    ...saved,
    get_story_options: () => ({
      dialects: [{ id: "standard", name: "Standard Mandarin" }, { id: "dongbei", name: "东北话" }],
      vocabulary: [],
      grammar: [],
      most_review_words: 10,
      packs: current,
      chosen: firstOptions,
    }),
    save_story_options: () => {
      throw "the disk is full";
    },
  });
  const { user } = await openApp();
  await user.click(dialect("Travel"));
  await user.click(dialect("东北话"));
  await user.click(button("旧的"));
  await settle();
  current = [packs[0], { id: "new", name: "Work", usable: true }];
  await user.click(button("New story"));
  await settle();

  expect(screen.queryByRole("radio", { name: "Travel" })).toBeNull();
  expect(dialect("Work").disabled).toBe(false);
  expect(dialect("Default").checked).toBe(true);
  expect(dialect("东北话").checked).toBe(true);
});

const customText = () => screen.queryByRole<HTMLTextAreaElement>("textbox", { name: "What should it be about?" });

test("a custom prompt is for one story, and is kept if that fails", async () => {
  const answers = [
    () => {
      throw "no connection";
    },
    () => chat("面包店"),
  ];
  const calls = fakeBackend({ get_story: () => answers.shift()!() });
  const { user } = await openApp();
  expect(customText()).toBeNull();
  await user.click(screen.getByText("Custom"));
  await new Promise((done) => setTimeout(done));
  expect(document.activeElement).toBe(customText());
  const write = () => button("Write story") as HTMLButtonElement;
  expect(write().disabled).toBe(true);
  await user.keyboard("Two sisters{Enter}open a bakery.");
  await user.click(write());
  await settle();

  screen.getByText(/no connection/);
  const custom = "Two sisters\nopen a bakery.";
  expect(customText()!.value).toBe(custom);
  await user.click(write());
  await settle();
  const asked = { options: firstOptions, custom };
  expect(calls("get_story")).toEqual([asked, asked]);
  // It isn't one of the options that are remembered.
  expect(calls("save_story_options")).toEqual([]);

  await user.click(button("New story"));
  await settle();
  expect(dialect("Default").checked).toBe(true);
  await user.click(dialect("Custom"));
  expect(customText()!.value).toBe("");
});

test("going back to a pack leaves the custom prompt out", async () => {
  const calls = fakeBackend();
  const { user } = await openApp();
  await user.click(dialect("Custom"));
  await user.type(customText()!, "A bakery");
  await user.click(dialect("Default"));
  expect(customText()).toBeNull();
  await user.click(button("Write story"));
  await settle();
  expect(calls("get_story")).toEqual([{ options: firstOptions }]);

  // It wasn't used yet, so it is still there.
  await user.click(button("New story"));
  await user.click(dialect("Custom"));
  expect(customText()!.value).toBe("A bakery");
});

test("only a click on the label moves on to the text box", async () => {
  fakeBackend();
  await openApp();
  const clicked = (element: HTMLElement, detail: number) =>
    fireEvent(element, new MouseEvent("click", { bubbles: true, cancelable: true, detail }));
  const settled = () => new Promise((done) => setTimeout(done));
  // As for an arrow key.
  await clicked(dialect("Custom"), 0);
  await settled();
  expect(customText()).not.toBeNull();
  expect(document.activeElement).not.toBe(customText());

  // WebKit passes a click on to the button with a detail of 0, but jsdom with the same one.
  const label = screen.getByText("Custom");
  label.addEventListener("click", (event) => event.preventDefault(), { once: true });
  await clicked(label, 1);
  await clicked(dialect("Custom"), 0);
  await settled();
  expect(document.activeElement).toBe(customText());
});

test("a pack that can't be used now is still the choice when it is back", async () => {
  let current = packs.slice(0, 1);
  const chosen = { ...firstOptions, pack: "travel" };
  const calls = fakeBackend({
    ...saved,
    get_story_options: () => ({
      dialects: [{ id: "standard", name: "Standard Mandarin" }, { id: "dongbei", name: "东北话" }],
      vocabulary: [],
      grammar: [],
      most_review_words: 10,
      packs: current,
      chosen,
    }),
  });
  const { user } = await openApp();
  expect(dialect("Default").checked).toBe(true);
  await user.click(dialect("东北话"));
  expect(calls("save_story_options")).toEqual([{ options: { ...chosen, dialect: "dongbei" } }]);

  current = packs;
  await user.click(button("旧的"));
  await settle();
  await user.click(button("New story"));
  await settle();
  expect(dialect("Travel").checked).toBe(true);
});
