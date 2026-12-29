import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import type { Backup } from "./api";
import App from "./App.svelte";
import Backups from "./Backups.svelte";
import { fakeBackend, settle } from "./testing/backend";

const backup = (name: string, words: number | null, reason: Backup["reason"] = "asked") => ({
  name,
  at: `2026-12-${name}T12:00:00Z`,
  reason,
  words,
});

let backups: Backup[];
let words: number | null;
beforeEach(() => {
  backups = [backup("02", 1), backup("01", null)];
  words = 1500;
});

const commands = {
  get_backups: () => ({ words, backups }),
  back_up: () => {
    backups = [backup("03", words), ...backups];
  },
  restore_backup: ({ name }: { name: string }) => {
    backups = [backup("04", words, "before_restore"), ...backups];
    words = backups.find((b) => b.name === name)!.words!;
  },
};

const rows = () => within(screen.getByRole("list", { name: "Backups" })).getAllByRole("listitem");
const button = (name: string | RegExp) => screen.getByRole("button", { name });

async function openPage() {
  const user = userEvent.setup();
  render(Backups, { onback: () => {} });
  await settle();
  return user;
}

test("a backup is made from the settings and listed", async () => {
  backups = [];
  fakeBackend({ ...commands, get_language_data: () => ({ state: "ready" }) });
  const user = userEvent.setup();
  render(App);
  await user.click(button("Settings"));
  await user.click(button("Backups"));
  await screen.findByText("There are no backups yet.");

  await user.click(button("Back up now"));
  await settle();

  expect(screen.getByRole("status").textContent).toBe("Backed up.");
  expect(rows()).toHaveLength(1);
  expect(rows()[0].textContent).toContain("1,500 words");
});

test("restoring asks first, and cancelling does nothing", async () => {
  const calls = fakeBackend(commands);
  const user = await openPage();

  await user.click(button(/^Restore Dec 2/));
  const question = screen.getByRole("group", { name: "Restore this backup?" });
  expect(question.textContent).toContain("Go back to 1 word, from 1,500 words now?");
  await user.click(button("Cancel"));

  expect(screen.queryByRole("group")).toBeNull();
  expect(calls("restore_backup")).toHaveLength(0);
});

test("restoring shows the vocabulary from before it in the list", async () => {
  const calls = fakeBackend(commands);
  const user = await openPage();

  await user.click(button(/^Restore Dec 2/));
  await user.click(button("Restore 1 word"));
  await settle();

  expect(calls("restore_backup")).toEqual([{ name: "02" }]);
  expect(screen.getByRole("status").textContent).toContain("is as it was on Dec 2, 2026");
  screen.getByText("Your vocabulary has 1 word now.");
  expect(rows()[0].textContent).toContain("1,500 words · Before another was restored");
});

test("a backup says why the app made it", async () => {
  backups = [backup("03", 5, "before_update"), backup("02", 5, "before_list")];
  fakeBackend(commands);
  await openPage();
  expect(rows()[0].textContent).toContain("5 words · Before an update of the app");
  expect(rows()[1].textContent).toContain("5 words · Before a word list was added");
});

test("a backup that can't be read can't be restored", async () => {
  fakeBackend(commands);
  await openPage();
  expect(rows()[1].textContent).toContain("Can’t be read");
  expect(within(rows()[1]).queryByRole("button")).toBeNull();
});

test("a backup can be restored when the vocabulary can't be read", async () => {
  words = null;
  const calls = fakeBackend(commands);
  const user = await openPage();

  screen.getByText(/^Your vocabulary can’t be read now/);
  await user.click(button(/^Restore Dec 2/));
  const question = screen.getByRole("group", { name: "Restore this backup?" });
  expect(question.textContent).toContain("Go back to 1 word? Words added");
  expect(question.textContent).not.toContain("you can return to it");
  await user.click(button("Restore 1 word"));
  await settle();

  expect(calls("restore_backup")).toEqual([{ name: "02" }]);
  screen.getByText("Your vocabulary has 1 word now.");
});

test("a vocabulary that can't be backed up is explained, without advice to restore", async () => {
  fakeBackend({
    ...commands,
    get_backups: () => {
      throw "It couldn’t be backed up first.";
    },
  });
  await openPage();
  expect(screen.getByRole("alert").textContent).toBe("It couldn’t be backed up first.");
  expect(screen.queryByText(/Restoring a backup may help/)).toBeNull();
});

test("a failure is explained, and the list stays", async () => {
  fakeBackend({
    ...commands,
    restore_backup: () => {
      throw "The backup is damaged.";
    },
  });
  const user = await openPage();

  await user.click(button(/^Restore Dec 2/));
  await user.click(button("Restore 1 word"));
  await settle();

  expect(screen.getByRole("alert").textContent).toBe("The backup is damaged.");
  expect(screen.getByRole("status").textContent).toBe("");
  expect(rows()).toHaveLength(2);
});
