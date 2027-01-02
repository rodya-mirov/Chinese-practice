import { invoke } from "@tauri-apps/api/core";

/** A chat, with the story it starts with. */
export interface Chat {
  id: string;
  title: string;
  text: string;
  /** The name of the story's dialect. Null for standard Mandarin. */
  dialect: string | null;
  /** Everything after the story. */
  messages: Message[];
  /** Whether the last message has no reply. */
  unanswered: boolean;
  /** How far the practising of its words has come, which is only done once. */
  practice: "new" | "started" | "finished";
}

export interface Message {
  sender: "app" | "user";
  text: string;
}

/** The chats that started on one day, such as "2026-12-24". */
export interface Day {
  date: string;
  chats: { id: string; title: string; practised: boolean }[];
}

/** Newest first. */
export const listChats = () => invoke<Day[]>("list_chats");
export const openChat = (id: string) => invoke<Chat>("open_chat", { id });

/** What a story was made from. */
export interface Origin {
  at: string;
  model: string;
  dialect: string;
  vocabulary: string;
  grammar: string;
  /** The words to practise that it was asked to use. */
  words: string[];
  /**
   * The construction to practise that it was asked to use, and the sentence of the story that has
   * it, if one was found.
   */
  construction: { pattern: string; sentence: string | null } | null;
  /** What it was asked to be about, if that was drawn. */
  premise: { person: string; place: string; situation: string; pack: string | null } | null;
  /** What it was asked to be about, if the user wrote that. */
  custom_premise: string | null;
  /** Everything the model was told, word for word. Null for a story from before this was kept. */
  prompt: {
    system: string;
    request: string;
    title_description: string;
    text_description: string;
    construction_description: string | null;
  } | null;
}

/** Of a chat that has been opened. */
export const getOrigin = (chat: string) => invoke<Origin>("get_origin", { chat });
/** Starts a new chat. The user's own words take the place of the ideas, if they are given. */
export const getStory = (options: StoryOptions, custom?: string) =>
  invoke<Chat>("get_story", { options, custom });

export interface StoryOptions {
  /** The id of one of the dialects. */
  dialect: string;
  /** How many words to practise the story is asked to use. */
  review_words: number;
  /** The id of one of the levels of vocabulary. */
  vocabulary: string;
  /** The id of one of the levels of grammar. */
  grammar: string;
  /** The id of the pack that its ideas are drawn from. */
  pack: string;
}

export interface Dialect {
  id: string;
  name: string;
}

/** How hard the words or the grammar of a story can be. */
export interface Level {
  id: string;
  name: string;
  /** What a story will aim for. */
  summary: string;
}

export interface StoryChoices {
  dialects: Dialect[];
  /** The easiest first, as for the grammar. */
  vocabulary: Level[];
  grammar: Level[];
  most_review_words: number;
  /** A pack can be used once it has enough ideas. */
  packs: { id: string; name: string; usable: boolean }[];
  /** What was saved last. */
  chosen: StoryOptions;
}

export const getStoryOptions = () => invoke<StoryChoices>("get_story_options");
/** Remembers them, also after the app is quit. */
export const saveStoryOptions = (options: StoryOptions) =>
  invoke("save_story_options", { options });

/** What stories can be about. Each one draws an idea from each list of one pack. */
export interface Pack {
  id: string;
  name: string;
  people: string[];
  places: string[];
  situations: string[];
}

export interface GivenIdeas {
  person?: string;
  place?: string;
  situation?: string;
}

export const getIdeas = () => invoke<Pack[]>("get_ideas");
/** The packs as they come with the app. */
export const getOriginalIdeas = () => invoke<Pack[]>("get_original_ideas");
/** Replaces all of them. Gives them as they were saved. */
export const saveIdeas = (packs: Pack[]) => invoke<Pack[]>("save_ideas", { packs });
/** Adds an empty pack at the end. */
export const createPack = (name: string) => invoke<Pack[]>("create_pack", { name });
/** Adds what is missing from a pack that came with the app, or all of it. */
export const addOriginalIdeas = (pack: string) => invoke<Pack[]>("add_original_ideas", { pack });
/** Puts a file that can't be read aside, and gives the ideas that came with the app. */
export const startIdeasOver = () => invoke<Pack[]>("start_ideas_over");
/**
 * What a model could be told to write about. The ideas that aren't given are drawn. Null if the
 * pack doesn't have enough.
 */
export const getIdeaExample = (pack: string, given: GivenIdeas) =>
  invoke<string | null>("get_idea_example", { pack, given });

/** Gives the reply. The message is kept even if there is none. */
export const sendMessage = (chat: string, text: string) =>
  invoke<string>("send_message", { chat, text });
/** Gives the reply to a message that got none. */
export const retry = (chat: string) => invoke<string>("retry", { chat });
/** Removes a message that got no reply. */
export const takeBack = (chat: string) => invoke("take_back", { chat });

export interface Model {
  id: string;
  name: string;
}

/** `chosen` is the id of the model in use. */
export const getModels = () => invoke<{ all: Model[]; chosen: string }>("get_models");
/** Lasts until the app is quit. */
export const chooseModel = (id: string) => invoke("choose_model", { id });

export const quit = () => invoke("quit");

/** Only whether a key is saved. The key itself never comes back to the interface. */
export const hasApiKey = () => invoke<boolean>("has_api_key");
export const saveApiKey = (key: string) => invoke("save_api_key", { key });
export const removeApiKey = () => invoke("remove_api_key");

export type Period = "day" | "week" | "month";
export type Split = "none" | "model" | "action" | "context";

export interface Totals {
  /** In US dollars, without the requests whose cost is unknown. */
  cost: number;
  requests: number;
  unknown: number;
}

export interface Series {
  /** Null for everything together, or for the leftovers. */
  name: string | null;
  /** Counts from 0. Null for the leftovers. */
  color: number | null;
}

export interface Spending {
  /** `start` is a date such as "2026-12-24". `parts` match `series`, and `contexts` match `contexts`. */
  bars: { start: string; total: Totals; parts: Totals[]; contexts: Totals[] }[];
  series: Series[];
  ticks: number[];
  shown: Totals;
  all_time: Totals;
  /** Every context there is, whichever is shown. */
  contexts: string[];
  made_up: boolean;
}

/** Of one context, or of all of them if it is null. */
export const getSpending = (period: Period, split: Split, context: string | null) =>
  invoke<Spending>("get_spending", { period, split, context });

/** `message` can be shown to the user as it is. */
export type LanguageData =
  | { state: "missing" | "downloading" | "ready" }
  | { state: "failed"; message: string };

export const getLanguageData = () => invoke<LanguageData>("get_language_data");
/** Answers once the download has ended, whether or not it worked. Joins one already running. */
export const downloadLanguageData = () => invoke<LanguageData>("download_language_data");

/** Answers once words can be looked up. Downloads the language data if it isn't there yet. */
export const prepareStudy = () => invoke("prepare_study");

/** Joining all of a text's parts gives it back exactly. */
export interface Part {
  text: string;
  /** Whether it is a Chinese word that can be looked up. */
  word: boolean;
  /** Whether it is in the user's vocabulary. */
  saved: boolean;
}

export const splitText = (text: string) => invoke<Part[]>("split_text", { text });

export interface Entry {
  traditional: string;
  pinyin: string;
  definitions: string[];
}

export interface Explanation {
  /** Likeliest first. Empty if only the word's characters are known. */
  entries: Entry[];
  /** Empty for a word that is a single character. */
  characters: { character: string; entries: Entry[] }[];
  /** Whether it is in the user's vocabulary. Null if that can't be read. */
  saved: boolean | null;
}

export const lookUp = (word: string) => invoke<Explanation>("look_up", { word });

/** Records that a word was looked up. `message` counts from 0 after the story, which is null. */
export const logLookup = (word: string, chat: string, message: number | null) =>
  invoke("log_lookup", { word, chat, message });

/** A word in the user's vocabulary. */
export interface SavedWord extends Standing {
  simplified: string;
  traditional: string;
  pinyin: string;
  meaning: string;
}

/** Where a word or a construction stands. */
export interface Standing {
  /** Whether it is left out of practice. */
  ignored: boolean;
  /** A new word was never reviewed. The others follow Anki. */
  state: "new" | "learning" | "review" | "relearning";
  /** When it is up for review again. Null for a new word, which always is. */
  due: string | null;
}

/** How many words are up for review. */
export const getUpForReview = () => invoke<{ due: number; new: number }>("get_up_for_review");

/** By when words are next up for review. Null for the order they were found in. */
export type ReviewOrder = "soonest" | "latest" | null;

/** Words or constructions by when they are next up for review, without ignored ones. A day is like "2027-01-05". */
export type ReviewGroup = "new" | "due" | "week" | "later" | { day: string };

/**
 * Finds words by characters, pinyin or English. Every word, if the query is blank. With a group,
 * only the words in it.
 */
export const searchWords = (query: string, group: ReviewGroup | null, order: ReviewOrder) =>
  invoke<SavedWord[]>("search_words", { query, group, order });

/** How many words, or constructions, are in each group, of the whole vocabulary. */
export interface Outlook {
  new: number;
  due: number;
  week: number;
  later: number;
  /** The next 14 days, starting tomorrow. */
  days: { date: string; words: number }[];
}

export const getOutlook = () => invoke<Outlook>("get_outlook");
/** Gives the words that this changed. */
export const ignoreWords = (words: string[], ignored: boolean) =>
  invoke<string[]>("ignore_words", { words, ignored });
/** When a word was looked up, newest first. */
export const getLookups = (word: string) => invoke<string[]>("get_lookups", { word });

/**
 * A word to practise. `entries` are the same as in study mode, and `looked_up` is how often it was
 * looked up in the chat.
 */
export type Card = SavedWord & { entries: Entry[]; looked_up: number };
/** A word that isn't in the vocabulary. */
export type OtherWord = Pick<Card, "simplified" | "entries">;

/** The chat's words that could be added to the vocabulary before practising. */
export const getNewWords = (chat: string) => invoke<OtherWord[]>("get_new_words", { chat });
/** Adds a word to the vocabulary as a new one. */
export const addWord = (word: string) => invoke("add_word", { word });

/** Grammar that belongs to particular words but isn't one word, such as 一边…一边…. */
export interface Construction {
  id: string;
  pattern: string;
  pinyin: string;
  meaning: string;
  /** How it is used. */
  note: string;
  example: string;
  translation: string;
}

/** One in the vocabulary. */
export type SavedConstruction = Construction & Standing;

/** The same three as for words. */
export const searchConstructions = (
  query: string,
  group: ReviewGroup | null,
  order: ReviewOrder,
) => invoke<SavedConstruction[]>("search_constructions", { query, group, order });
export const getConstructionOutlook = () => invoke<Outlook>("get_construction_outlook");
/** Gives the ids of those that this changed. */
export const ignoreConstructions = (ids: string[], ignored: boolean) =>
  invoke<string[]>("ignore_constructions", { ids, ignored });

/** One version of the HSK. */
export interface Edition {
  id: string;
  name: string;
  summary: string;
  revised: string;
  made_by: string;
  source: string;
  source_url: string;
  official_url: string;
  /** How many words the list of each level has, from level 1. A level includes the ones below it. */
  sizes: number[];
}

export interface ListPreview {
  words: number;
  /** The words that aren't in the vocabulary. */
  new: Pick<SavedWord, "simplified" | "pinyin" | "meaning">[];
  /** How many words the vocabulary has now. */
  vocabulary: number;
}

export const getWordLists = () => invoke<Edition[]>("get_word_lists");
/** What adding a list would do. Changes nothing. */
export const previewWordList = (edition: string, level: number) =>
  invoke<ListPreview>("preview_word_list", { edition, level });
/** Backs up the vocabulary, adds the list's new words, and gives how many there were. */
export const addWordList = (edition: string, level: number) =>
  invoke<number>("add_word_list", { edition, level });

/**
 * Settles the cards of a chat, or goes on after an interruption with those that aren't finished.
 */
export const startPractice = (chat: string) =>
  invoke<{ cards: Card[]; construction: Construction | null; drill: Drill }>("start_practice", {
    chat,
  });
/** Closes the chat for practice. */
export const finishPractice = (chat: string) => invoke("finish_practice", { chat });

export type Grade = "again" | "hard" | "good" | "easy";

/** What a flashcard is about: a word, or the id of a construction. */
export type CardId = { word: string } | { construction: string };

export interface Drill {
  /** The cards that aren't finished, in the order they come next. */
  left: CardId[];
  /** How many cards are finished. */
  done: number;
  /** How many of those left have been graded, and only need one more "good". */
  halfway: number;
  /**
   * In how many days the first card left would be due after each grade. Null if it would come back
   * in this drill instead.
   */
  outcomes: Record<Grade, number | null> | null;
}

/** Records how well a card was remembered, after this many milliseconds. */
export const gradeCard = (chat: string, card: CardId, grade: Grade, tookMs: number) =>
  invoke<{ review: string; drill: Drill }>("grade_card", { chat, card, grade, tookMs });
/** Takes back a grade, by the id of its review. */
export const undoGrade = (chat: string, review: string) =>
  invoke<Drill>("undo_grade", { chat, review });

export interface Backup {
  /** What identifies it. */
  name: string;
  at: string;
  reason: "asked" | "before_restore" | "before_list" | "before_update";
  /** How many words it has. Null if it can't be read. */
  words: number | null;
}

/** The backups of the vocabulary, newest first. `words` is how many words there are now, or null if
    they can't be read. */
export const getBackups = () => invoke<{ words: number | null; backups: Backup[] }>("get_backups");
export const backUp = () => invoke("back_up");
/** Makes the vocabulary as it was in a backup. What was there is backed up first. */
export const restoreBackup = (name: string) => invoke("restore_backup", { name });

export interface Credit {
  name: string;
  used_for: string;
  url: string;
  license: string;
  license_url: string | null;
  /** The license's text, where it has to be shown. */
  notice: string | null;
}

export interface Credits {
  language: Credit[];
  libraries: Credit[];
}

export const getCredits = () => invoke<Credits>("get_credits");
/** Opens one of the links in the credits in the browser. */
export const openLink = (url: string) => invoke("open_link", { url });
