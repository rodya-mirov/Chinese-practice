import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import App from "./App.svelte";
import { chat, fakeBackend, later, newStory, settle } from "./testing/backend";

const entry = (pinyin: string, ...definitions: string[]) => ({
  traditional: "",
  pinyin,
  definitions,
});

const explanations: Record<string, unknown> = {
  小猫: {
    saved: true,
    entries: [entry("xiǎo māo", "kitten")],
    characters: [
      { character: "小", entries: [entry("xiǎo", "small")] },
      { character: "猫", entries: [entry("māo", "cat")] },
    ],
  },
  长: { entries: [entry("cháng", "long"), entry("zhǎng", "to grow")], characters: [], saved: false },
};

const story = chat("小猫", { text: "小猫  很长。\n下一行\n\n长小猫。" });

/** Splits off the two words above, and leaves everything else as it is. */
const split = ({ text }: { text: string }) =>
  text
    .split(/(小猫|长)/)
    .filter((part) => part !== "")
    .map((part) => ({ text: part, word: part in explanations, saved: part === "小猫" }));

const study = {
  get_story: () => story,
  prepare_study: () => null,
  split_text: split,
  look_up: ({ word }: { word: string }) => explanations[word],
};

const mode = () => screen.getByRole("button", { name: "Study mode" });
const log = () => screen.getByRole("log");
const words = (name: string) => within(log()).queryAllByRole("button", { name });
const panel = () => screen.getByRole("complementary", { name: "Word" });

async function openChat() {
  const user = userEvent.setup();
  render(App);
  await newStory(user);
  await screen.findByRole("heading", { name: "小猫" });
  return user;
}

test("normal mode is plain text, and looks nothing up", async () => {
  const calls = fakeBackend(study);
  await openChat();

  expect(within(log()).queryAllByRole("button")).toHaveLength(0);
  expect(screen.queryByRole("complementary")).toBeNull();
  expect(mode().getAttribute("aria-pressed")).toBe("false");
  expect(calls("prepare_study")).toHaveLength(0);
});

test("study mode covers the title, the story, and messages both ways", async () => {
  fakeBackend({ ...study, send_message: () => "Yes, 小猫 is a kitten." });
  const user = await openChat();
  await user.click(mode());
  await settle();
  expect(words("小猫")).toHaveLength(3);

  await user.type(screen.getByRole("textbox"), "Is 小猫 a cat?{Enter}");
  await settle();

  expect(words("小猫")).toHaveLength(5);
});

test("a new message has its text by the time the chat scrolls to it", async () => {
  fakeBackend({ ...study, send_message: () => "A kitten." });
  const user = await openChat();
  await user.click(mode());
  await settle();
  const shown: (string | null)[] = [];
  const reveal = vi
    .spyOn(Element.prototype, "scrollIntoView")
    .mockImplementation(function (this: Element) {
      if (this.matches("article")) shown.push(this.querySelector("p")!.textContent);
    });

  await user.type(screen.getByRole("textbox"), "长?{Enter}");
  await screen.findByText("A kitten.");
  reveal.mockRestore();

  expect(shown).toEqual(["长?", "A kitten."]);
});

test("study mode doesn't change the text", async () => {
  fakeBackend(study);
  const user = await openChat();
  const text = () => [...log().querySelectorAll("h1, p")].map((p) => p.textContent);
  const before = text();
  expect(before).toEqual(["小猫", "小猫  很长。\n下一行", "长小猫。"]);

  await user.click(mode());
  await settle();
  expect(words("长")).toHaveLength(2);
  expect(text()).toEqual(before);

  await user.click(mode());
  expect(text()).toEqual(before);
  expect(within(log()).queryAllByRole("button")).toHaveLength(0);
  expect(screen.queryByRole("complementary")).toBeNull();
});

test("a word's own meaning comes before its characters", async () => {
  fakeBackend(study);
  const user = await openChat();
  await user.click(mode());
  await settle();

  await user.click(words("小猫")[1]);
  await settle();

  const shown = panel().textContent!;
  const order = ["xiǎo māo", "kitten", "small", "cat"].map((text) => shown.indexOf(text));
  expect(order).not.toContain(-1);
  expect(order).toEqual([...order].sort((a, b) => a - b));
  // Only the one that was clicked, not the same word elsewhere.
  expect(words("小猫").map((word) => word.getAttribute("aria-pressed"))).toEqual([
    "false",
    "true",
    "false",
  ]);
});

test("words in the vocabulary are told apart, in the text and in the panel", async () => {
  fakeBackend(study);
  const user = await openChat();
  await user.click(mode());
  await settle();
  const marks = (name: string) =>
    words(name).map((word) => [word.classList.contains("saved"), word.getAttribute("title")]);
  expect(marks("小猫")).toEqual(Array(3).fill([true, "In your vocabulary"]));
  expect(marks("长")).toEqual(Array(2).fill([false, null]));

  await user.click(words("小猫")[0]);
  await settle();
  within(panel()).getByText("In your vocabulary");

  await user.click(words("长")[0]);
  await settle();
  within(panel()).getByText("Not in your vocabulary");
});

test("a vocabulary that can't be read isn't mentioned", async () => {
  fakeBackend({ ...study, look_up: () => ({ ...(explanations["长"] as object), saved: null }) });
  const user = await openChat();
  await user.click(mode());
  await settle();
  await user.click(words("长")[0]);
  await settle();

  within(panel()).getByText("cháng");
  expect(panel().textContent).not.toContain("vocabulary");
});

test("every reading is shown, and replaces the previous word", async () => {
  fakeBackend(study);
  const user = await openChat();
  await user.click(mode());
  await settle();
  await user.click(words("小猫")[0]);
  await settle();

  await user.click(words("长")[0]);
  await settle();

  within(panel()).getByText("cháng");
  within(panel()).getByText("zhǎng");
  expect(panel().textContent).not.toContain("kitten");
});

test("a slow answer doesn't replace the word clicked after it", async () => {
  const slow = later();
  fakeBackend({
    ...study,
    look_up: ({ word }) => (word === "小猫" ? slow.promise : explanations[word]),
  });
  const user = await openChat();
  await user.click(mode());
  await settle();
  await user.click(words("小猫")[0]);
  await user.click(words("长")[0]);

  slow.resolve(explanations["小猫"]);
  await settle();

  within(panel()).getByText("cháng");
  expect(panel().textContent).not.toContain("kitten");
});

test("each lookup is recorded with the message it was in", async () => {
  const calls = fakeBackend({ ...study, send_message: () => "Yes, 小猫 is a kitten." });
  const user = await openChat();
  await user.type(screen.getByRole("textbox"), "Is 小猫 a cat?{Enter}");
  await user.click(mode());
  await settle();
  const [title, , , asked, reply] = words("小猫");

  for (const word of [title, title, asked, reply, words("长")[0]]) await user.click(word);

  const lookup = (word: string, message: number | null) => ({ word, chat: "小猫", message });
  expect(calls("log_lookup")).toEqual([
    lookup("小猫", null),
    lookup("小猫", 0),
    lookup("小猫", 1),
    lookup("长", null),
  ]);
});

test("a word is explained even if the lookup can't be recorded", async () => {
  vi.spyOn(console, "error").mockImplementationOnce(() => {});
  fakeBackend({
    ...study,
    log_lookup: () => {
      throw "broken";
    },
  });
  const user = await openChat();
  await user.click(mode());
  await settle();

  await user.click(words("长")[0]);
  await settle();

  within(panel()).getByText("cháng");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("clicking a word leaves the focus in the message box", async () => {
  fakeBackend(study);
  const user = await openChat();
  await user.click(mode());
  await settle();

  await user.click(words("长")[0]);

  expect(document.activeElement).toBe(screen.getByRole("textbox"));
});

test("a dictionary that isn't ready is explained, and can be tried again", async () => {
  const first = later();
  const answers = [first.promise, null];
  fakeBackend({ ...study, prepare_study: () => answers.shift() });
  const user = await openChat();
  await user.click(mode());
  expect(panel().textContent).toContain("Getting the dictionary ready");
  first.reject("No internet.");
  expect((await screen.findByRole("alert")).textContent).toContain("No internet.");
  expect(words("小猫")).toHaveLength(0);

  await user.click(screen.getByRole("button", { name: "Try again" }));
  await settle();

  expect(words("小猫")).toHaveLength(3);
  expect(screen.queryByRole("alert")).toBeNull();
});

test.each(["before", "after"])("a failure %s another request succeeds isn't shown", async (when) => {
  const [first, second] = [later(), later()];
  const answers = [first.promise, second.promise];
  fakeBackend({ ...study, prepare_study: () => answers.shift() });
  const user = await openChat();
  await user.click(mode());
  await user.click(mode());
  await user.click(mode());

  if (when === "before") first.reject("No internet.");
  await settle();
  second.resolve(null);
  await settle();
  if (when === "after") first.reject("No internet.");
  await settle();
  await user.click(words("长")[0]);
  await settle();

  within(panel()).getByText("cháng");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("study mode stays on in other chats, until it is turned off", async () => {
  const stories = [story, chat("长", { text: "长长。" })];
  fakeBackend({ ...study, get_story: () => stories.shift() });
  const user = await openChat();
  await user.click(mode());
  await newStory(user);
  await screen.findByRole("heading", { name: "长" });
  await settle();

  expect(mode().getAttribute("aria-pressed")).toBe("true");
  expect(words("长")).toHaveLength(3);
});
