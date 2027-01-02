import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import type { Edition } from "./api";
import App from "./App.svelte";
import { fakeBackend, later, settle } from "./testing/backend";
import WordLists from "./WordLists.svelte";

const edition = (id: string, sizes: number[]): Edition => ({
  id,
  name: id.toUpperCase(),
  summary: `About ${id}.`,
  revised: "2012",
  made_by: "The makers",
  source: "A copy",
  source_url: "https://copy.example",
  official_url: "https://official.example",
  sizes,
});

const word = (simplified: string) => ({ simplified, pinyin: "yī", meaning: `${simplified} means` });

let missing: string[];
beforeEach(() => {
  missing = ["猫", "狗"];
});

const commands = {
  get_word_lists: () => [edition("old", [150, 301, 598]), edition("new", [300, 497, 988])],
  preview_word_list: ({ level }: { level: number }) => ({
    words: [150, 301, 598][level - 1],
    new: missing.map(word),
    vocabulary: 1212 - missing.length,
  }),
  add_word_list: () => {
    const added = missing.length;
    missing = [];
    return added;
  },
};

const button = (name: string) => screen.getByRole("button", { name });
const radio = (name: RegExp) => screen.getByRole("radio", { name });
const section = (name: string) => screen.getByRole("region", { name });

async function openPage(level: number) {
  const user = userEvent.setup();
  render(WordLists, { onback: () => {} });
  await settle();
  await user.click(radio(/^OLD/));
  await user.click(radio(new RegExp(`^Level ${level}`)));
  await settle();
  return user;
}

test("the page opens from the words, and Back returns to them", async () => {
  fakeBackend({ ...commands, search_words: () => [] });
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("Words"));
  await user.click(button("Add a word list…"));
  screen.getByRole("heading", { name: "Add a word list" });

  await user.click(button("← Back"));

  screen.getByRole("heading", { name: "Vocabulary" });
});

test("a list says what it is and what it would add", async () => {
  const calls = fakeBackend(commands);
  await openPage(3);

  const text = section("OLD, level 3").textContent!.replace(/\s+/g, " ");
  expect(text).toContain("There are 598 words in this list, of which 2 are new to you.");
  expect(text).toContain("It has all of OLD levels 1 and 2, and 297 more.");
  expect(text).toContain("The makers");
  expect(text).toContain("2012");
  const words = within(screen.getByRole("list", { name: "New words" })).getAllByRole("listitem");
  expect(words.map((w) => w.textContent)).toHaveLength(2);
  expect(words[0].textContent).toContain("猫 means");
  expect(calls("preview_word_list")).toEqual([{ edition: "old", level: 3 }]);
  expect(calls("add_word_list")).toHaveLength(0);
});

test("nothing is added without a confirmation that has the numbers", async () => {
  const calls = fakeBackend(commands);
  const user = await openPage(1);

  await user.click(button("Add to my vocabulary…"));
  const question = screen.getByRole("group", { name: "Add these words?" });
  expect(question.textContent!.replace(/\s+/g, " ")).toContain("grow from 1,210 words to 1,212.");
  // A double click on the button before would land on the first one.
  expect(within(question).getAllByRole("button")[0]).toBe(button("Cancel"));
  await user.click(button("Cancel"));
  expect(calls("add_word_list")).toHaveLength(0);

  await user.click(button("Add to my vocabulary…"));
  await user.click(button("Add 2 words"));
  await settle();

  expect(calls("add_word_list")).toEqual([{ edition: "old", level: 1 }]);
  expect(screen.getByRole("status").textContent).toContain("Added 2 words.");
  expect(section("OLD, level 1").textContent).toContain("you have all of them already");
  expect(screen.queryByRole("button", { name: /^Add/ })).toBeNull();
});

test("choosing another list takes back the question", async () => {
  fakeBackend(commands);
  const user = await openPage(1);
  await user.click(button("Add to my vocabulary…"));

  await user.click(radio(/^NEW/));
  await settle();

  section("NEW, level 1");
  expect(screen.queryByRole("group", { name: "Add these words?" })).toBeNull();
});

test("a slow answer for another list is ignored", async () => {
  const slow = later();
  fakeBackend({
    ...commands,
    preview_word_list: (args: { level: number }) =>
      args.level === 1 ? slow.promise : commands.preview_word_list(args),
  });
  const user = await openPage(1);
  await user.click(radio(/^Level 2/));
  await settle();

  slow.resolve({ words: 1, new: [], vocabulary: 5 });
  await settle();

  expect(section("OLD, level 2").textContent).toContain("301 words");
});

test("a failure is explained, and can be tried again", async () => {
  let fails = true;
  fakeBackend({
    ...commands,
    preview_word_list: (args: { level: number }) => {
      if (fails) throw "No internet.";
      return commands.preview_word_list(args);
    },
  });
  const user = await openPage(1);
  expect(screen.getByRole("alert").textContent).toContain("No internet.");
  expect(screen.queryByRole("button", { name: /^Add/ })).toBeNull();

  fails = false;
  await user.click(button("Try again"));
  await settle();

  expect(screen.queryByRole("alert")).toBeNull();
  button("Add to my vocabulary…");
});
