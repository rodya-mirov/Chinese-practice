import { fireEvent, render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import type { SavedWord } from "./api";
import App from "./App.svelte";
import { fakeBackend, later, outlook, settle } from "./testing/backend";
import Words from "./Words.svelte";

const word = (simplified: string, pinyin: string, meaning: string, ignored = false): SavedWord => ({
  simplified,
  traditional: simplified,
  pinyin,
  meaning,
  ignored,
  state: "new",
  due: null,
});

let saved: SavedWord[];
beforeEach(() => {
  saved = [word("猫", "māo", "cat"), word("狗", "gǒu", "dog"), word("鸟", "niǎo", "bird", true)];
});

/** Finds words by their meaning, and keeps which ones are ignored. */
const vocabulary = {
  search_words: ({ query }: { query: string }) => saved.filter((w) => w.meaning.includes(query)),
  ignore_words: ({ words, ignored }: { words: string[]; ignored: boolean }) => {
    const changed = saved.filter((w) => words.includes(w.simplified) && w.ignored !== ignored);
    saved = saved.map((w) => (changed.includes(w) ? { ...w, ignored } : w));
    return changed.map((w) => w.simplified);
  },
  get_lookups: () => [],
  look_up: ({ word }: { word: string }) => ({
    entries: [{ traditional: word, pinyin: "yī", definitions: [`${word} one`, `${word} two`] }],
    characters: [],
    saved: true,
  }),
};

async function openPage() {
  const user = userEvent.setup();
  render(Words, { onback: () => {}, onconstructions: () => {}, onlists: () => {} });
  await settle();
  return user;
}

const rows = () => within(screen.getByRole("list", { name: "Words" })).getAllByRole("listitem");
const listed = () => rows().map((row) => within(row).getByRole("button").textContent);
const ignored = () => saved.filter((w) => w.ignored).map((w) => w.simplified);
const button = (name: string) => screen.getByRole("button", { name });
const box = (name: string) => screen.getByRole<HTMLInputElement>("checkbox", { name });
const panel = () => within(screen.getByRole("complementary"));

test("the page opens from the sidebar, and Back returns to the stories", async () => {
  fakeBackend(vocabulary);
  const user = userEvent.setup();
  render(App);
  await settle();

  await user.click(button("Words"));
  await settle();
  expect(listed()).toEqual(["猫", "狗", "鸟"]);
  expect(rows()[0].textContent).toContain("māo");
  expect(rows()[0].textContent).toContain("cat");

  await user.click(button("← Back"));
  await user.click(button("Hide sidebar"));
  await user.click(button("Words"));
  screen.getByRole("heading", { name: "Words" });
});

test("searching shows what was found", async () => {
  const calls = fakeBackend(vocabulary);
  const user = await openPage();
  const search = screen.getByRole("searchbox");

  await user.type(search, "do");
  await settle();
  expect(listed()).toEqual(["狗"]);
  expect(calls("search_words").at(-1)).toEqual({ query: "do", group: null, order: null });

  await user.type(search, "x");
  await settle();
  screen.getByText("Nothing matches “dox”.");

  await user.clear(search);
  await settle();
  expect(listed()).toEqual(["猫", "狗", "鸟"]);
});

test("the header sorts by next review, and keeps the selection", async () => {
  // The order itself is worked out by the Rust side.
  const calls = fakeBackend({
    ...vocabulary,
    search_words: (args) => {
      const found = vocabulary.search_words(args);
      return args.order === "latest" ? found.reverse() : found;
    },
  });
  const user = await openPage();
  const orders = () => calls("search_words").map((args) => (args as { order: unknown }).order);
  await user.click(box("Select 猫"));

  await user.click(button("Next review, not sorted"));
  await user.click(button("Next review, soonest first"));
  await settle();
  expect(orders()).toEqual([null, "soonest", "latest"]);
  expect(listed()).toEqual(["鸟", "狗", "猫"]);
  expect(box("Select 猫").checked).toBe(true);
  screen.getByText("1 word selected");

  // A search and a change both keep the order.
  await user.type(screen.getByRole("searchbox"), "d");
  await settle();
  expect(calls("search_words").at(-1)).toEqual({ query: "d", group: null, order: "latest" });
  await user.click(button("狗"));
  await user.click(panel().getByRole("button", { name: "Ignore" }));
  await settle();
  expect(calls("search_words").at(-1)).toEqual({ query: "d", group: null, order: "latest" });

  button("Next review, latest first").focus();
  await user.keyboard("{Enter}");
  await settle();
  expect(orders().at(-1)).toBe(null);
  button("Next review, not sorted");
});

test("changing the order draws a long list from the top again", async () => {
  saved = Array.from({ length: 1000 }, (_, i) => word(`字${i}`, "zì", "character"));
  fakeBackend(vocabulary);
  const user = await openPage();
  const list = screen.getByRole("list", { name: "Words" });
  await fireEvent.scroll(list);
  expect(rows()).toHaveLength(400);
  // Nothing can really be scrolled here.
  const scrolled: unknown[] = [];
  list.scrollTo = (to?: unknown) => void scrolled.push(to);
  await user.click(button("Next review, not sorted"));
  await settle();
  expect(rows()).toHaveLength(200);
  expect(scrolled).toEqual([{ top: 0 }]);
});

/** Finds only the new words, and the ones due on January 5. */
const grouped = {
  ...vocabulary,
  search_words: (args: { query: string; group: unknown }) => {
    const { group } = args;
    const due = typeof group === "object" && group ? "2027-01-05T12:00:00Z" : null;
    const found = vocabulary.search_words(args);
    return group ? found.filter((w) => !w.ignored && w.due === due) : found;
  },
};
const january = (from: number) =>
  Array.from({ length: 14 }, (_, i) => ({
    date: `2027-01-${String(from + i).padStart(2, "0")}`,
    words: from + i === 5 ? 1 : 0,
  }));

test("a count lists only its words, and there are ways back", async () => {
  const calls = fakeBackend({
    ...grouped,
    get_outlook: () => outlook({ new: 1, week: 1234, days: january(2) }),
  });
  saved[1] = { ...saved[1], state: "review", due: "2027-01-05T12:00:00Z" };
  const user = await openPage();
  const group = () => (calls("search_words").at(-1) as { group: unknown }).group;
  button("1,234 Next 7 days");
  await user.click(box("Select 狗"));

  await user.click(button("1 New"));
  await settle();
  expect(group()).toBe("new");
  expect(listed()).toEqual(["猫"]);
  expect(button("1 New").getAttribute("aria-pressed")).toBe("true");
  screen.getByText("Only words that are new");
  expect(screen.queryByText("1 word selected")).toBeNull();
  await user.click(button("Show all words"));
  await settle();
  expect(listed()).toEqual(["猫", "狗", "鸟"]);

  await user.click(button("Tuesday, January 5: 1 word due"));
  await settle();
  expect(group()).toEqual({ day: "2027-01-05" });
  expect(listed()).toEqual(["狗"]);
  screen.getByText("Only words that are due on Jan 5");
  await user.click(button("Tuesday, January 5: 1 word due"));
  await settle();
  expect(group()).toBeNull();
  expect(listed()).toEqual(["猫", "狗", "鸟"]);
});

test("a group without words says so, and doesn't look like an empty database", async () => {
  saved = [{ ...saved[1], state: "review", due: "2027-01-05T12:00:00Z" }];
  fakeBackend(grouped);
  const user = await openPage();
  await user.click(button("0 New"));
  await settle();
  screen.getByText("No words are new.");
  await user.type(screen.getByRole("searchbox"), "x");
  await settle();
  screen.getByText("No words that match “x” are new.");
  await user.clear(screen.getByRole("searchbox"));
  await user.click(button("Show all words"));
  await settle();
  expect(listed()).toEqual(["狗"]);
});

test("ignored words and a group aren't listed together", async () => {
  fakeBackend(grouped);
  const user = await openPage();
  await user.click(box("Only ignored words"));
  await user.click(button("0 New"));
  await settle();
  expect(box("Only ignored words").checked).toBe(false);
  expect(listed()).toEqual(["猫", "狗"]);
  await user.click(box("Only ignored words"));
  await settle();
  expect(listed()).toEqual(["鸟"]);
  expect(screen.queryByRole("button", { name: "Show all words" })).toBeNull();
});

test("the counts and the list follow changes and the time", async () => {
  let now = outlook({ new: 2, days: january(2) });
  fakeBackend({ ...grouped, get_outlook: () => now });
  const user = await openPage();
  await user.click(button("Tuesday, January 5: 1 word due"));
  await settle();
  screen.getByText("No words are due on Jan 5.");

  // That day starts, so it isn't ahead any more.
  now = outlook({ new: 2, due: 1, days: january(6) });
  await fireEvent.focus(window);
  await settle();
  button("1 Due now");
  expect(screen.queryByRole("button", { name: "Show all words" })).toBeNull();
  expect(listed()).toEqual(["猫", "狗", "鸟"]);

  await user.click(button("猫"));
  now = outlook({ new: 1, due: 1, days: january(6) });
  await user.click(panel().getByRole("button", { name: "Ignore" }));
  await settle();
  button("1 New");
});

test("arrow keys move between the days of the forecast", async () => {
  fakeBackend({ ...grouped, get_outlook: () => outlook({ days: january(2) }) });
  const user = await openPage();
  const chart = within(screen.getByRole("group", { name: "Words that come due each day" }));
  const bars = chart.getAllByRole("button");
  expect(bars.map((bar) => bar.tabIndex)).toEqual([0, ...Array(13).fill(-1)]);
  bars[0].focus();
  await user.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}{Enter}");
  await settle();
  expect(bars[3].getAttribute("aria-pressed")).toBe("true");
  expect(bars[3].tabIndex).toBe(0);
  await user.keyboard("{End}");
  expect(document.activeElement).toBe(bars[13]);
});

test("the counts and the list are read again every minute", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  try {
    const counts = [outlook({ new: 3 }), outlook({ new: 2, due: 1 })];
    const calls = fakeBackend({ ...vocabulary, get_outlook: () => counts.shift() });
    await openPage();
    button("3 New");
    const searches = calls("search_words").length;
    vi.advanceTimersByTime(60_000);
    await settle();
    button("2 New");
    button("1 Due now");
    expect(calls("search_words")).toHaveLength(searches + 1);
  } finally {
    vi.useRealTimers();
  }
});

test("the forecast is folded in a low window, until the user chooses", async () => {
  const before = window.innerHeight;
  const resize = async (height: number) => {
    window.innerHeight = height;
    await fireEvent(window, new Event("resize"));
  };
  try {
    fakeBackend(vocabulary);
    const user = await openPage();
    const summary = screen.getByText("Coming up in the next 14 days");
    const open = () => summary.closest("details")!.open;
    expect(open()).toBe(true);
    await resize(500);
    expect(open()).toBe(false);
    await resize(700);
    expect(open()).toBe(true);

    await user.click(summary);
    expect(open()).toBe(false);
    await resize(900);
    expect(open()).toBe(false);
    await user.click(summary);
    await resize(500);
    expect(open()).toBe(true);
  } finally {
    window.innerHeight = before;
  }
});

test("with nothing coming up, the forecast says so", async () => {
  fakeBackend({ ...vocabulary, get_outlook: () => outlook({ new: 2 }) });
  await openPage();
  screen.getByText(/^Nothing comes due in these days/);
});

test("counts that fail say why, and the list still works", async () => {
  fakeBackend({
    ...vocabulary,
    get_outlook: () => {
      throw "damaged";
    },
  });
  await openPage();
  expect(screen.getByRole("alert").textContent).toBe("Couldn’t count the words: damaged");
  expect(listed()).toHaveLength(3);
});

test("an answer to an earlier search doesn't replace a later one", async () => {
  const slow = later();
  fakeBackend({
    ...vocabulary,
    search_words: (args) => (args.query === "d" ? slow.promise : vocabulary.search_words(args)),
  });
  const user = await openPage();
  await user.type(screen.getByRole("searchbox"), "do");
  await settle();
  slow.resolve([saved[2]]);
  await settle();
  expect(listed()).toEqual(["狗"]);
});

test("a word shows when it was looked up", async () => {
  const calls = fakeBackend({
    ...vocabulary,
    get_lookups: ({ word }) => (word === "猫" ? ["2026-12-27T12:00:00Z", "2026-12-25T12:00:00Z"] : []),
  });
  const user = await openPage();

  await user.click(button("猫"));
  await settle();
  expect(calls("get_lookups")).toEqual([{ word: "猫" }]);
  const lookups = within(panel().getByRole("list", { name: "Looked up" }));
  const times = lookups.getAllByRole("listitem");
  expect(times.map((time) => time.textContent?.split(", 2026")[0])).toEqual(["Dec 27", "Dec 25"]);

  await user.click(button("狗"));
  await settle();
  panel().getByText("Never");
});

test("a word has its meanings one by one, from the dictionary if it can be read", async () => {
  saved[1].meaning = "dog; hound";
  fakeBackend({
    ...vocabulary,
    look_up: (args) => {
      if (args.word === "狗") throw "no internet";
      return vocabulary.look_up(args);
    },
  });
  const user = await openPage();
  const meanings = () => panel().getAllByRole("listitem").map((item) => item.textContent);

  await user.click(button("猫"));
  await settle();
  expect(meanings()).toEqual(["猫 one", "猫 two"]);
  await user.click(button("狗"));
  await settle();
  expect(meanings()).toEqual(["dog", "hound"]);
  panel().getByText("gǒu");
});

test("one word can be ignored, and that can be undone", async () => {
  fakeBackend(vocabulary);
  const user = await openPage();
  await user.click(button("猫"));

  await user.click(panel().getByRole("button", { name: "Ignore" }));
  await settle();
  expect(ignored()).toEqual(["猫", "鸟"]);
  within(rows()[0]).getByText("Ignored");

  await user.click(panel().getByRole("button", { name: "Stop ignoring" }));
  await settle();
  expect(ignored()).toEqual(["鸟"]);
  expect(within(rows()[0]).queryByText("Ignored")).toBeNull();
});

test("many words can be ignored at once, and undoing leaves the others ignored", async () => {
  fakeBackend(vocabulary);
  const user = await openPage();

  await user.click(box("Select all"));
  screen.getByText("3 words selected");
  await user.click(button("Ignore selected"));
  await settle();
  expect(ignored()).toEqual(["猫", "狗", "鸟"]);
  // One of them was ignored before.
  expect(screen.getByRole("status").textContent).toContain("Ignored 2 words.");
  expect(box("Select all").checked).toBe(false);

  await user.click(button("Undo"));
  await settle();
  expect(ignored()).toEqual(["鸟"]);
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
});

test("only words that are in the list can be selected", async () => {
  fakeBackend(vocabulary);
  const user = await openPage();
  await user.click(box("Select 猫"));

  await user.type(screen.getByRole("searchbox"), "dog");
  await settle();
  expect(screen.queryByText("1 word selected")).toBeNull();

  await user.click(box("Select all"));
  await user.click(button("Ignore selected"));
  await settle();
  expect(ignored()).toEqual(["狗", "鸟"]);
});

test("words that leave the list are no longer selected", async () => {
  const slow = later();
  fakeBackend({
    ...vocabulary,
    search_words: (args) => (args.query === "dog" ? slow.promise : vocabulary.search_words(args)),
  });
  const user = await openPage();
  await user.type(screen.getByRole("searchbox"), "dog");
  await settle();
  // The list from before is still there.
  await user.click(box("Select all"));
  slow.resolve([saved[1]]);
  await settle();
  screen.getByText("1 word selected");
  await user.click(button("Ignore selected"));
  await settle();
  expect(ignored()).toEqual(["狗", "鸟"]);

  await user.clear(screen.getByRole("searchbox"));
  await user.click(box("Only ignored words"));
  await user.click(box("Select 鸟"));
  await user.click(button("鸟"));
  await user.click(panel().getByRole("button", { name: "Stop ignoring" }));
  await settle();
  expect(listed()).toEqual(["狗"]);
  expect(screen.queryByText("1 word selected")).toBeNull();
});

test("an action that changes nothing leaves the change before it to undo", async () => {
  fakeBackend(vocabulary);
  const user = await openPage();
  await user.click(box("Select 猫"));
  await user.click(button("Ignore selected"));
  await settle();
  await user.click(box("Select 鸟"));
  await user.click(button("Ignore selected"));
  await settle();

  await user.click(button("Undo"));
  await settle();
  expect(ignored()).toEqual(["鸟"]);
});

test("ignored words can be listed by themselves", async () => {
  fakeBackend(vocabulary);
  const user = await openPage();
  await user.click(box("Only ignored words"));
  expect(listed()).toEqual(["鸟"]);

  await user.click(box("Select 鸟"));
  await user.click(button("Stop ignoring selected"));
  await settle();
  screen.getByText("No words are ignored.");
});

test("a change that fails says why, and changes nothing", async () => {
  fakeBackend({
    ...vocabulary,
    ignore_words: () => {
      throw "broken";
    },
  });
  const user = await openPage();
  await user.click(box("Select 猫"));
  await user.click(button("Ignore selected"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("broken");
  screen.getByText("1 word selected");
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
});

test("a long list is drawn in parts, but selected as a whole", async () => {
  saved = Array.from({ length: 5000 }, (_, i) => word(`字${i}`, "zì", "character"));
  fakeBackend(vocabulary);
  const user = await openPage();
  expect(rows()).toHaveLength(200);

  // Nothing has a size here, so the end is always near.
  await fireEvent.scroll(screen.getByRole("list", { name: "Words" }));
  expect(rows()).toHaveLength(400);

  await user.click(box("Select all"));
  screen.getByText("5,000 words selected");
});

test("an empty database says so", async () => {
  saved = [];
  fakeBackend(vocabulary);
  await openPage();
  screen.getByText("There are no words in the vocabulary database yet.");
  expect(screen.queryByRole("searchbox")).toBeNull();
});

test("words that can't be read say why, and can be tried again", async () => {
  let broken = true;
  fakeBackend({
    ...vocabulary,
    search_words: (args) => {
      if (broken) throw "damaged";
      return vocabulary.search_words(args);
    },
  });
  const user = await openPage();
  expect(screen.getByRole("alert").textContent).toContain("damaged");

  broken = false;
  await user.click(button("Try again"));
  await settle();
  expect(listed()).toHaveLength(3);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("each word says when it is due", async () => {
  const past = new Date(Date.now() - 60_000).toISOString();
  saved = [
    word("猫", "māo", "cat"),
    { ...word("狗", "gǒu", "dog"), state: "relearning", due: past },
    { ...word("鸟", "niǎo", "bird"), state: "review", due: "2099-03-04T12:00:00Z" },
    { ...word("鱼", "yú", "fish", true), state: "review", due: past },
  ];
  fakeBackend(vocabulary);
  const user = await openPage();

  const marks = ["New", "Due", "Due Mar 4, 2099", "Ignored"];
  marks.forEach((mark, row) => within(rows()[row]).getByText(mark));

  await user.click(button("狗"));
  expect(panel().getByText(/^Relearning/).textContent).toContain("due since");
  await user.click(button("鸟"));
  expect(panel().getByText(/^In review/).textContent).toContain("due Mar 4, 2099");
  await user.click(button("猫"));
  panel().getByText("New");
});
