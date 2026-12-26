import { invoke } from "@tauri-apps/api/core";

export interface Story {
  title: string;
  text: string;
}

export const getStory = () => invoke<Story>("get_story");
export const sendMessage = (text: string) => invoke<string>("send_message", { text });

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
