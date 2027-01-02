import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import App from "./App.svelte";
import Constructions from "./Constructions.svelte";
import { fakeBackend, settle } from "./testing/backend";

const construction = (id: string, pattern: string) => ({
  id,
  pattern,
  pinyin: "yī … yī …",
  meaning: `${id} meaning`,
  note: `${id} note`,
  example: `${pattern}。`,
  translation: `${id} translation`,
});

let chosen: Set<string>;
beforeEach(() => {
  chosen = new Set(["also"]);
});

const list = {
  get_constructions: () =>
    [construction("while", "一边…一边…"), construction("also", "就是…也…")].map((one) => ({
      ...one,
      chosen: chosen.has(one.id),
    })),
  choose_constructions: ({ ids, chosen: now }: { ids: string[]; chosen: boolean }) => {
    for (const id of ids) now ? chosen.add(id) : chosen.delete(id);
  },
};

const box = (name: string) => screen.getByRole<HTMLInputElement>("checkbox", { name });
const button = (name: string) => screen.getByRole("button", { name });

async function openPage() {
  render(Constructions, { onback: () => {} });
  await settle();
  return userEvent.setup();
}

test("the page opens from the words, and Back returns to them", async () => {
  fakeBackend({ ...list, search_words: () => [] });
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("Words"));
  await settle();
  await user.click(button("Constructions"));
  await settle();

  const rows = within(screen.getByRole("list", { name: "Constructions" })).getAllByRole("listitem");
  for (const text of ["一边…一边…", "while meaning", "while note", "while translation"])
    expect(rows[0].textContent).toContain(text);
  await user.click(button("← Back"));
  screen.getByRole("heading", { name: "Words" });
});

test("constructions are chosen and taken out again", async () => {
  fakeBackend(list);
  const user = await openPage();
  expect(box("Practise 一边…一边…").checked).toBe(false);
  expect(box("Practise 就是…也…").checked).toBe(true);
  screen.getByText("1 of 2 chosen");

  await user.click(box("Practise 一边…一边…"));
  await user.click(box("Practise 就是…也…"));
  await settle();
  expect([...chosen]).toEqual(["while"]);
});

test("all of them are chosen at once", async () => {
  const calls = fakeBackend(list);
  const user = await openPage();
  expect(box("Practise all").indeterminate).toBe(true);
  await user.click(box("Practise all"));
  await settle();
  // Only the ones that this changes.
  expect(calls("choose_constructions")).toEqual([{ ids: ["while"], chosen: true }]);
  screen.getByText("2 of 2 chosen");

  await user.click(box("Practise all"));
  await settle();
  expect(chosen.size).toBe(0);
});

test("a choice that isn't saved is taken back", async () => {
  fakeBackend({
    ...list,
    choose_constructions: () => {
      throw "locked";
    },
  });
  const user = await openPage();
  await user.click(box("Practise 一边…一边…"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("locked");
  expect(box("Practise 一边…一边…").checked).toBe(false);
});
