import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { Card, Grade, OtherWord } from "./api";
import App from "./App.svelte";
import { chat, fakeBackend, later, settle } from "./testing/backend";

const entry = (pinyin: string, ...definitions: string[]) => ({ traditional: "", pinyin, definitions });

const word = (simplified: string, pinyin: string, meaning: string): Card => ({
  simplified,
  traditional: simplified,
  pinyin,
  meaning,
  ignored: false,
  state: "new",
  due: null,
  entries: [entry(pinyin, meaning)],
  looked_up: 0,
});

const cards = [word("猫", "māo", "cat"), word("狗", "gǒu", "dog")];
const outcomes = { again: null, hard: 1, good: 2, easy: 8 };

/** Keeps a queue as the real one does, except that one pass finishes any word. */
function drilling(cards: Card[], others: OtherWord[] = []) {
  const words = cards.map((card) => card.simplified);
  let reviews: { card: { word: string }; grade: Grade }[] = [];
  const drill = () => {
    const last = (word: string) => reviews.map((review) => review.card.word).lastIndexOf(word);
    const unfinished = words.filter((word) => (reviews[last(word)]?.grade ?? "again") === "again");
    const left = unfinished.sort((a, b) => last(a) - last(b));
    return { left: left.map((word) => ({ word })), done: words.length - left.length, halfway: 0, outcomes };
  };
  return {
    list_chats: () => [{ date: "2025-12-24", chats: ["旧的", "别的"].map((id) => ({ id, title: id, practised: false })) }],
    open_chat: ({ id }: { id: string }) => chat(id),
    get_new_words: () => others,
    start_practice: () => {
      const now = drill();
      const left = now.left.map(({ word }) => cards.find((card) => card.simplified === word));
      return { cards: left, construction: null, drill: now };
    },
    grade_card: (review: { card: { word: string }; grade: Grade }) => {
      reviews = [...reviews, review];
      return { review: String(reviews.length), drill: drill() };
    },
    undo_grade: () => {
      reviews = reviews.slice(0, -1);
      return drill();
    },
    finish_practice: () => null,
  };
}

const button = (name: string) => screen.getByRole("button", { name });
const show = "Show pinyin and meaning";

async function practise() {
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("旧的"));
  await settle();
  await user.click(button("Mark practice"));
  await settle();
  return user;
}

test("goes through the words one by one", async () => {
  const calls = fakeBackend(drilling(cards));
  const user = await practise();
  expect(calls("start_practice")).toEqual([{ chat: "旧的" }]);
  screen.getByRole("heading", { name: "猫" });
  screen.getByText("0 of 2 done");
  expect(screen.queryByText("cat")).toBeNull();
  expect(screen.queryByRole("button", { name: "Good" })).toBeNull();

  await user.click(button(show));
  screen.getByText("māo");
  screen.getByText("cat");
  await user.click(button("Again"));
  await settle();

  screen.getByRole("heading", { name: "狗" });
  screen.getByText("0 of 2 done");
  expect(screen.queryByText("dog")).toBeNull();
  await user.click(button(show));
  await user.click(button("Easy"));
  await settle();

  // The missed one comes back, also right after itself, until it is remembered.
  for (const grade of ["Again", "Good"]) {
    screen.getByRole("heading", { name: "猫" });
    screen.getByText("1 of 2 done");
    expect(screen.queryByText("cat")).toBeNull();
    await user.click(button(show));
    await user.click(button(grade));
    await settle();
  }
  screen.getByText("Done. You practised 2 cards.");
  expect(calls("grade_card")).toMatchObject([
    { chat: "旧的", card: { word: "猫" }, grade: "again" },
    { card: { word: "狗" }, grade: "easy" },
    { card: { word: "猫" }, grade: "again" },
    { card: { word: "猫" }, grade: "good" },
  ]);
  const [{ tookMs }] = calls("grade_card") as { tookMs: number }[];
  expect(Number.isInteger(tookMs) && tookMs >= 0).toBe(true);

  await user.click(button("← Back to the story"));
  screen.getByRole("textbox", { name: "Your message" });
});

test("an answer says how often the word was looked up", async () => {
  const lookedUp = [6, 1, 0].map((looked_up, n) => ({ ...word("猫狗鸟"[n], "pīn", ""), looked_up }));
  const calls = fakeBackend(drilling(lookedUp));
  const user = await practise();
  const reminder = () => screen.queryByText(/You looked this up/)?.textContent?.trim();
  const reminders = [];
  for (const grade of ["Easy", "Hard", "Good"]) {
    // It would give away that the word was hard.
    expect(reminder()).toBeUndefined();
    await user.click(button(show));
    reminders.push(reminder());
    // Where it is noticed.
    const line = screen.queryByText(/You looked this up/);
    const below = line?.compareDocumentPosition(screen.getByText("pīn"));
    if (line) expect(below).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    await user.click(button(grade));
    await settle();
  }
  expect(reminders).toEqual([
    "You looked this up 6 times during the story.",
    "You looked this up once during the story.",
    undefined,
  ]);
  expect(calls("grade_card")).toMatchObject([{ grade: "easy" }, { grade: "hard" }, { grade: "good" }]);
});

test("each grade says what it would do", async () => {
  const drill = { left: [{ word: "猫" }, { word: "狗" }], done: 0, halfway: 0, outcomes: { again: null, hard: null, good: null, easy: 8 } };
  const next = { left: [{ word: "狗" }, { word: "猫" }], done: 0, halfway: 1, outcomes: { again: null, hard: null, good: 1, easy: 20 } };
  fakeBackend({
    ...drilling(cards),
    start_practice: () => ({ cards, construction: null, drill }),
    grade_card: () => ({ review: "1", drill: next }),
  });
  const user = await practise();
  const names = ["Again", "Hard", "Good", "Easy"];
  const labels = () => names.map((name) => button(name).querySelector(".outcome")?.textContent);
  screen.getByText("0 of 2 done");
  await user.click(button(show));
  expect(labels()).toEqual(["this session", "this session", "this session", "8d"]);
  await user.click(button("Good"));
  await settle();
  // It counts for something, although the word isn't finished.
  screen.getByText("0 of 2 done · 1 needs one more “good”");
  await user.click(button(show));
  expect(labels()).toEqual(["this session", "this session", "1d", "20d"]);
  expect(button("Good").title).toBe("Good (3): due in 1 day, and then comes back with a later story");
  expect(button("Again").title).toBe("Again (1): comes back in this session");
});

test("works with the keyboard", async () => {
  const calls = fakeBackend(drilling(cards));
  const user = await practise();
  // A grade means nothing before the answer is shown.
  await user.keyboard("1");
  await settle();
  expect(calls("grade_card")).toEqual([]);

  await user.keyboard("{Enter}");
  await user.keyboard("2");
  await settle();
  await user.keyboard("{Enter}");
  await user.keyboard("{Enter}");
  await settle();
  expect(calls("grade_card")).toMatchObject([{ grade: "hard" }, { grade: "good" }]);
});

test("holding a key down doesn't go through the cards", async () => {
  fakeBackend(drilling(cards));
  await practise();
  const held = await fireEvent.keyDown(button(show), { key: "Enter", repeat: true });
  expect(held).toBe(false);
});

test("an answer that can't be saved can be given again", async () => {
  const answers = [
    () => {
      throw "disk full";
    },
    () => ({ review: "1", drill: { left: [{ word: "狗" }], done: 1, halfway: 0, outcomes } }),
  ];
  fakeBackend({ ...drilling(cards), grade_card: () => answers.shift()!() });
  const user = await practise();
  await user.click(button(show));
  await user.click(button("Good"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("disk full");
  screen.getByRole("heading", { name: "猫" });

  await user.click(button("Good"));
  await settle();
  screen.getByRole("heading", { name: "狗" });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("two quick answers count once", async () => {
  const saved = later();
  const calls = fakeBackend({ ...drilling(cards), grade_card: () => saved.promise });
  const user = await practise();
  await user.click(button(show));
  await user.keyboard("33");
  expect(calls("grade_card")).toHaveLength(1);
  saved.resolve({ review: "1", drill: { left: [{ word: "狗" }], done: 1, halfway: 0, outcomes } });
  await settle();
  screen.getByRole("heading", { name: "狗" });
});

test("a chat with nothing to practise says so", async () => {
  fakeBackend(drilling([]));
  const user = await practise();
  screen.getByText("Nothing in this chat is up for review.");
  // Later messages may still bring some.
  await user.click(button("← Back to the story"));
  button("Mark practice");
});

test("a failure to find the words can be tried again", async () => {
  const answers = [
    () => {
      throw "no internet";
    },
    drilling(cards).start_practice,
  ];
  fakeBackend({ ...drilling(cards), start_practice: () => answers.shift()!() });
  const user = await practise();
  expect(screen.getByRole("alert").textContent).toContain("no internet");
  // Nothing has been practised yet.
  button("旧的");
  await user.click(button("Try again"));
  await settle();
  screen.getByRole("heading", { name: "猫" });
});

test("an answer has every reading, with its meanings one by one", async () => {
  const long = { ...word("长", "", ""), entries: [entry("cháng", "long", "length"), entry("zhǎng", "to grow")] };
  fakeBackend(drilling([long]));
  const user = await practise();
  await user.click(button(show));
  screen.getByText("cháng");
  screen.getByText("zhǎng");
  const meanings = screen.getAllByRole("listitem").map((item) => item.textContent);
  expect(meanings.slice(-3)).toEqual(["long", "length", "to grow"]);
});

/** Keeps how far the first chat's practice has come, as the real one does. */
function remembering() {
  const commands = drilling(cards);
  let practised = false;
  let started = false;
  return {
    ...commands,
    list_chats: () => [
      {
        date: "2025-12-24",
        chats: [
          { id: "旧的", title: "旧的", practised },
          { id: "别的", title: "别的", practised: false },
        ],
      },
    ],
    open_chat: ({ id }: { id: string }) =>
      chat(id, id === "旧的" && started ? { practice: practised ? "finished" : "started" } : {}),
    start_practice: () => {
      started = true;
      return commands.start_practice();
    },
    finish_practice: () => {
      practised = true;
    },
    search_words: () => [],
  };
}

test("practice goes on where it was after a look at another page", async () => {
  fakeBackend(remembering());
  const user = await practise();
  await user.click(button(show));
  await user.click(button("Good"));
  await settle();
  screen.getByText("1 of 2 done");

  await user.click(button("Words"));
  await settle();
  await user.click(button("← Back"));
  await settle();
  screen.getByText("1 of 2 done");
  screen.getByRole("heading", { name: "狗" });
});

test("practice can be left and continued, also after a restart", async () => {
  const commands = remembering();
  fakeBackend(commands);
  const user = await practise();
  await user.click(button(show));
  await user.click(button("Again"));
  await settle();
  await user.click(button("← Back to the story"));
  // Not done yet, so it isn't marked.
  button("旧的");
  button("Continue practice");

  cleanup();
  render(App);
  await settle();
  await user.click(button("旧的"));
  await settle();
  await user.click(button("Continue practice"));
  await settle();
  screen.getByRole("heading", { name: "狗" });
  await user.click(button(show));
  await user.click(button("Good"));
  await settle();
  // The missed one wasn't forgotten, but what was graded before can't be undone any more.
  screen.getByRole("heading", { name: "猫" });
  screen.getByText("1 of 2 done");
});

test("a chat is marked and closed for practice when it is finished", async () => {
  const calls = fakeBackend(remembering());
  const user = await practise();
  for (const _ of cards) {
    await user.click(button(show));
    await user.click(button("Good"));
    await settle();
  }
  screen.getByText("Done. You practised 2 cards.");
  button("旧的");
  // Return doesn't close the chat, but the button is the next thing the keyboard reaches.
  await user.keyboard("{Enter}");
  button("旧的");
  await user.tab();
  expect(document.activeElement).toBe(button("Finish"));

  await user.click(button("Finish"));
  await settle();
  expect(calls("finish_practice")).toEqual([{ chat: "旧的" }]);
  button("旧的 practised");
  expect((button("Practised") as HTMLButtonElement).disabled).toBe(true);
  screen.getByRole("textbox", { name: "Your message" });

  await user.click(button("别的"));
  await settle();
  expect((button("Mark practice") as HTMLButtonElement).disabled).toBe(false);
});

test("a chat that was finished before can't be practised again", async () => {
  fakeBackend({
    ...drilling(cards),
    open_chat: ({ id }: { id: string }) => chat(id, { practice: "finished" }),
  });
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("旧的"));
  await settle();
  expect((button("Practised") as HTMLButtonElement).disabled).toBe(true);
});

const others = [
  { simplified: "就", entries: [entry("jiù", "then", "just")] },
  { simplified: "大伟", entries: [entry("Dà wěi", "David")] },
];

test("words outside the vocabulary can be added before the cards", async () => {
  const added: Card[] = [];
  const calls = fakeBackend({
    ...drilling(cards, others),
    add_word: () => {
      added.push(word("就", "jiù", "then"));
    },
    start_practice: () => drilling([cards[1], ...added]).start_practice(),
  });
  const user = await practise();
  screen.getByText("Not in your vocabulary");
  screen.getByText("jiù");
  screen.getByText("just");
  // Nothing is settled yet, so the chat can still go on and practice start afresh.
  expect(calls("start_practice")).toEqual([]);
  await user.keyboard("{Enter}");
  expect(calls("start_practice")).toEqual([]);
  await user.click(button("Add 就"));
  await settle();
  await user.click(button("Added 就"));
  await user.click(button("Start drill"));
  await settle();

  // The other one was skipped, and nothing is said about it.
  expect(calls("add_word")).toEqual([{ word: "就" }]);
  expect(screen.queryByText("Not in your vocabulary")).toBeNull();
  screen.getByText("0 of 2 done");
});

test("the drill waits for a word that is still being added", async () => {
  const saved = later();
  const calls = fakeBackend({ ...drilling(cards, others), add_word: () => saved.promise });
  const user = await practise();
  await user.click(button("Add 就"));
  await user.click(button("Start drill"));
  await settle();
  expect(calls("start_practice")).toEqual([]);
  saved.resolve(null);
  await settle();
  screen.getByRole("heading", { name: "猫" });
});

test("the drill doesn't start past a word that couldn't be added", async () => {
  const saved = later();
  const calls = fakeBackend({ ...drilling(cards, others), add_word: () => saved.promise });
  const user = await practise();
  await user.click(button("Add 就"));
  await user.click(button("Start drill"));
  saved.reject("disk full");
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("disk full");
  expect(calls("start_practice")).toEqual([]);

  // It can be left out.
  await user.click(button("Start drill"));
  await settle();
  screen.getByRole("heading", { name: "猫" });
});

test("a drill that goes on doesn't offer new words", async () => {
  const calls = fakeBackend({
    ...drilling(cards, others),
    open_chat: ({ id }: { id: string }) => chat(id, { practice: "started" }),
  });
  const user = userEvent.setup();
  render(App);
  await settle();
  await user.click(button("旧的"));
  await settle();
  await user.click(button("Continue practice"));
  await settle();
  screen.getByRole("heading", { name: "猫" });
  expect(calls("get_new_words")).toEqual([]);
});

test("without cards, new words can still be looked through", async () => {
  fakeBackend(drilling([], others));
  const user = await practise();
  button("Add 大伟");
  await user.click(button("Start drill"));
  await settle();
  screen.getByText("Nothing in this chat is up for review.");
});

test("grades can be undone one by one, also at the end", async () => {
  const calls = fakeBackend(drilling(cards));
  const user = await practise();
  const undo = () => button("Undo") as HTMLButtonElement;
  expect(undo().disabled).toBe(true);
  for (const _ of cards) {
    await user.click(button(show));
    await user.click(button("Good"));
    await settle();
  }
  screen.getByText("Done. You practised 2 cards.");

  await user.click(undo());
  await settle();
  // With the answer, so that another grade can be given at once.
  screen.getByRole("heading", { name: "狗" });
  screen.getByText("dog");
  screen.getByText("1 of 2 done");
  await user.keyboard("{Meta>}z{/Meta}");
  await settle();
  screen.getByRole("heading", { name: "猫" });
  screen.getByText("0 of 2 done");
  expect(undo().disabled).toBe(true);
  await user.keyboard("{Meta>}z{/Meta}");
  await settle();
  expect(calls("undo_grade")).toEqual([
    { chat: "旧的", review: "2" },
    { chat: "旧的", review: "1" },
  ]);

  await user.keyboard("1");
  await settle();
  screen.getByRole("heading", { name: "狗" });
  // The time is that of the first answer, not of changing it.
  const grades = calls("grade_card") as { card: { word: string }; grade: Grade; tookMs: number }[];
  expect(grades.at(-1)).toMatchObject({ card: { word: "猫" }, grade: "again", tookMs: grades[0].tookMs });
});

test("a grade that can't be undone says so", async () => {
  fakeBackend({
    ...drilling(cards),
    undo_grade: () => {
      throw "disk full";
    },
  });
  const user = await practise();
  await user.click(button(show));
  await user.click(button("Good"));
  await settle();
  await user.click(button("Undo"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("disk full");
  screen.getByRole("heading", { name: "狗" });
});

test("a word that can't be added can be tried again", async () => {
  const answers = [
    () => {
      throw "disk full";
    },
    () => null,
  ];
  fakeBackend({
    ...drilling([], others),
    add_word: () => answers.shift()!(),
  });
  const user = await practise();
  await user.click(button("Add 就"));
  await settle();
  expect(screen.getByRole("alert").textContent).toContain("disk full");
  await user.click(button("Add 就"));
  await settle();
  button("Added 就");
  expect(screen.queryByRole("alert")).toBeNull();
});

const construction = {
  id: "jiushi-ye",
  pattern: "就是…也…",
  pinyin: "jiùshì … yě …",
  meaning: "even if…, still…",
  note: "The spoken form.",
  example: "就是下雨，我也要去。",
  translation: "Even if it rains, I’m going.",
};

test("the construction of the story has a card too, which can be undone", async () => {
  const left = [{ construction: construction.id }, { word: "猫" }];
  const calls = fakeBackend({
    ...drilling(cards),
    start_practice: () => ({
      cards: [cards[0]],
      construction,
      drill: { left, done: 0, halfway: 0, outcomes },
    }),
    grade_card: () => ({ review: "1", drill: { left: left.slice(1), done: 1, halfway: 0, outcomes } }),
    undo_grade: () => ({ left, done: 0, halfway: 0, outcomes }),
  });
  const user = await practise();
  const { id, pattern, ...answer } = construction;
  screen.getByRole("heading", { name: pattern });
  screen.getByText("0 of 2 done");
  expect(screen.queryByText(answer.meaning)).toBeNull();
  await user.click(button(show));
  for (const text of Object.values(answer)) screen.getByText(text);
  await user.click(button("Good"));
  await settle();
  expect(calls("grade_card")).toMatchObject([{ card: { construction: id }, grade: "good" }]);
  screen.getByRole("heading", { name: "猫" });

  // Back to its answer.
  await user.click(button("Undo"));
  await settle();
  screen.getByRole("heading", { name: pattern });
  screen.getByText(answer.meaning);
});

test("a practice with only a construction can be left and continued", async () => {
  const left = [{ construction: construction.id }];
  fakeBackend({
    ...drilling([]),
    start_practice: () => ({ cards: [], construction, drill: { left, done: 0, halfway: 0, outcomes } }),
  });
  const user = await practise();
  screen.getByRole("heading", { name: construction.pattern });
  await user.click(button("← Back to the story"));
  button("Continue practice");
});
