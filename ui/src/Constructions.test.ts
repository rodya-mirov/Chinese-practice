import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import type { SavedConstruction } from "./api";
import App from "./App.svelte";
import { fakeBackend, outlook, settle } from "./testing/backend";

const construction = (id: string, pattern: string): SavedConstruction => ({
  id,
  pattern,
  pinyin: "yī … yī …",
  meaning: `${id} meaning`,
  note: `${id} note`,
  example: `${pattern}。`,
  translation: `${id} translation`,
  ignored: false,
  state: "new",
  due: null,
});

let saved: SavedConstruction[];
beforeEach(() => {
  saved = [construction("while", "一边…一边…"), construction("also", "就是…也…")];
});

const vocabulary = {
  search_words: ({ query }: { query: string }) =>
    ["猫", "狗"]
      .filter((word) => word.includes(query))
      .map((simplified) => ({ ...saved[0], simplified, traditional: simplified, meaning: simplified })),
  search_constructions: ({ query }: { query: string }) => saved.filter((one) => one.id.includes(query)),
  get_construction_outlook: () => outlook({ new: 2 }),
  ignore_constructions: ({ ids, ignored }: { ids: string[]; ignored: boolean }) => {
    saved = saved.map((one) => (ids.includes(one.id) ? { ...one, ignored } : one));
    return ids;
  },
};

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const tab = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });
const search = () => screen.getByRole<HTMLInputElement>("searchbox");
const panel = () => within(screen.getByRole("complementary"));
const listed = (name: string) =>
  within(screen.getByRole("list", { name }))
    .getAllByRole("listitem")
    .map((row) => within(row).getByRole("button").textContent);

/** Opens the constructions, from the words. */
async function openPage(commands = {}) {
  const calls = fakeBackend({ ...vocabulary, ...commands });
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("Words"));
  await settle();
  await user.click(tab("Constructions"));
  await settle();
  return { user, calls };
}

test("words and constructions are tabs of one page, and each keeps its search", async () => {
  const { user, calls } = await openPage();
  expect(listed("Constructions")).toEqual(["一边…一边…", "就是…也…"]);
  expect(screen.queryByRole("list", { name: "Words" })).toBeNull();
  // Words are added there, not constructions.
  expect(screen.queryByRole("button", { name: /word list/ })).toBeNull();
  await user.type(search(), "also");
  await settle();
  expect(calls("search_constructions").at(-1)).toEqual({ query: "also", group: null, order: null });
  expect(listed("Constructions")).toEqual(["就是…也…"]);

  await user.click(tab("Words"));
  await settle();
  expect(search().value).toBe("");
  expect(listed("Words")).toEqual(["猫", "狗"]);
  button(/word list/);

  const before = calls("search_constructions").length;
  await user.click(tab("Constructions"));
  await settle();
  expect(search().value).toBe("also");
  // It may have changed in the meantime.
  expect(calls("search_constructions")).toHaveLength(before + 1);
  await user.click(button("← Back"));
  button("New story");
});

test("constructions have counts and a row each, without any checkboxes", async () => {
  const { user, calls } = await openPage();
  screen.getByText("2 constructions");
  expect(screen.queryAllByRole("checkbox")).toEqual([]);
  const row = screen.getAllByRole("listitem").find((row) => row.textContent?.includes("一边"));
  for (const text of ["yī … yī …", "while meaning", "New"]) expect(row!.textContent).toContain(text);

  await user.click(button("2 New"));
  await settle();
  expect(calls("search_constructions").at(-1)).toEqual({ query: "", group: "new", order: null });
  await user.click(button("Show all constructions"));
  await user.click(button("Next review, not sorted"));
  await settle();
  expect(calls("search_constructions").at(-1)).toEqual({ query: "", group: null, order: "soonest" });
});

test("clicking a construction explains it, and it can be ignored there", async () => {
  const { user } = await openPage();
  await user.click(button("一边…一边…"));
  for (const text of ["while meaning", "while note", "一边…一边…。", "while translation"])
    panel().getByText(text);

  await user.click(panel().getByRole("button", { name: "Ignore" }));
  await settle();
  expect(saved.map((one) => one.ignored)).toEqual([true, false]);
  screen.getByText("Ignored 1 construction.");
  await user.click(button("Undo"));
  await settle();
  expect(saved.map((one) => one.ignored)).toEqual([false, false]);
});
