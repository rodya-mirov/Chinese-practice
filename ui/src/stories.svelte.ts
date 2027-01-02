import { SvelteMap, SvelteSet } from "svelte/reactivity";
import {
  finishPractice,
  getStory,
  getStoryOptions,
  listChats,
  openChat,
  prepareStudy,
  retry,
  saveStoryOptions,
  sendMessage,
  startPractice,
  takeBack,
  type Chat,
  type Day,
  type Dialect,
  type Level,
  type Message,
  type StoryChoices,
  type StoryOptions,
} from "./api";

/** A chat that has been opened. It lives on while another chat or page is shown. */
export class LiveChat {
  readonly id: string;
  readonly title: string;
  readonly text: string;
  /** The name of the story's dialect. Null for standard Mandarin. */
  readonly dialect: string | null;
  messages = $state<Message[]>([]);
  /** Whether the last message has no reply yet. */
  unanswered = $state(false);
  practice = $state<Chat["practice"]>("new");
  waiting = $state(false);
  /** Why there is no reply, if it is known. */
  error = $state("");
  /** What has been typed but not sent. */
  draft = $state("");
  /** How far down it was read. Undefined to start at the newest message. */
  scroll: number | undefined;
  #takingBack = false;

  constructor({ id, title, text, dialect, messages, unanswered, practice }: Chat) {
    this.id = id;
    this.title = title;
    this.text = text;
    this.dialect = dialect;
    this.messages = messages;
    this.unanswered = unanswered;
    this.practice = practice;
  }

  get canSend() {
    return !this.waiting && !this.unanswered && this.draft.trim() !== "";
  }

  send() {
    if (!this.canSend) return;
    const text = this.draft;
    this.messages.push({ sender: "user", text });
    this.draft = "";
    this.unanswered = true;
    return this.#waitFor(sendMessage(this.id, text));
  }

  async retry() {
    if (this.#takingBack) return;
    return this.#waitFor(retry(this.id));
  }

  /** Moves a message that got no reply back to the box for typing. */
  async edit() {
    // A second click would find nothing left to take back.
    if (this.#takingBack) return;
    this.#takingBack = true;
    try {
      await takeBack(this.id);
    } catch (error) {
      this.error = String(error);
      return;
    } finally {
      this.#takingBack = false;
    }
    const text = this.messages.pop()?.text ?? "";
    this.unanswered = false;
    this.error = "";
    this.draft = this.draft.trim() === "" ? text : `${text}\n${this.draft}`;
  }

  async #waitFor(request: Promise<string>) {
    this.error = "";
    this.waiting = true;
    try {
      const text = await request;
      this.messages.push({ sender: "app", text });
      this.unanswered = false;
    } catch (error) {
      this.error = String(error);
    } finally {
      // So that what is new is in view, if the user is elsewhere and comes back.
      this.scroll = undefined;
      this.waiting = false;
    }
  }
}

/** Everything the stories screen shows. It is kept while other pages are open. */
export class Stories {
  days = $state.raw<Day[]>([]);
  listError = $state("");
  /** Dates of the days whose chats are hidden. */
  collapsed = new SvelteSet<string>();

  /** The id of the chat on screen, or "new" for the screen where a new story is asked for. */
  showing = $state("new");
  openError = $state("");
  /** The id of the chat whose words are being practised in place of its text. */
  practising = $state<string>();
  /** The id of the chat that shows how its story was made in place of its text. */
  origin = $state<string>();
  /** Whether a story is being written. There is only ever one at a time. */
  writing = $state(false);
  storyError = $state("");

  dialects = $state.raw<Dialect[]>([]);
  vocabulary = $state.raw<Level[]>([]);
  grammar = $state.raw<Level[]>([]);
  mostReviewWords = $state(0);
  packs = $state.raw<StoryChoices["packs"]>([]);
  /** What the next story should be like. Undefined until the last choice has been read. */
  options = $state.raw<StoryOptions>();
  /** Whether the next story is about what the user writes, and not drawn from the pack. */
  custom = $state(false);
  /** What the user wrote for it. Only kept until there is a story. */
  customText = $state("");
  /** Why the last choice couldn't be saved. */
  optionsError = $state("");

  /** Whether the sidebar is open, where there is room for it beside the text. */
  sidebar = $state(true);

  // Study mode, which carries over from chat to chat.
  study = $state(false);
  studyReady = $state(false);
  studyError = $state("");

  #chats = new SvelteMap<string, LiveChat>();

  /** The chat on screen, once it has been read. */
  get chat() {
    return this.#chats.get(this.showing);
  }

  async list() {
    try {
      this.days = await listChats();
      this.listError = "";
    } catch (error) {
      this.listError = String(error);
    }
  }

  async open(id: string) {
    this.showing = id;
    this.practising = undefined;
    this.origin = undefined;
    this.openError = "";
    if (this.#chats.has(id)) return;
    try {
      const chat = await openChat(id);
      // Clicking twice asks twice, and the first answer may already be in use.
      if (!this.#chats.has(id)) this.#chats.set(id, new LiveChat(chat));
    } catch (error) {
      if (this.showing === id) this.openError = String(error);
    }
  }

  /** Opens a chat at how its story was made. */
  showOrigin(id: string) {
    this.open(id);
    this.origin = id;
  }

  /** Settles the cards of a chat, or finds those that are left. */
  async startPractice(chat: LiveChat) {
    const practice = await startPractice(chat.id);
    // Without cards it hasn't started, because later messages may still bring some.
    if (practice.drill.done + practice.drill.left.length > 0) chat.practice = "started";
    return practice;
  }

  async finishPractice(chat: LiveChat) {
    await finishPractice(chat.id);
    chat.practice = "finished";
    this.practising = undefined;
    this.list();
  }

  /**
   * The id of the pack that the next story draws from. It is the first one if the chosen one can't
   * be used, as in Rust. The choice itself is kept, because that pack can come back.
   */
  get pack() {
    const usable = this.packs.filter(({ usable }) => usable);
    return (usable.find(({ id }) => id === this.options?.pack) ?? usable[0])?.id;
  }

  /** Also finds the packs that were changed meanwhile. Keeps what was chosen since the start. */
  async loadOptions() {
    const { dialects, vocabulary, grammar, most_review_words, packs, chosen } =
      await getStoryOptions();
    this.dialects = dialects;
    this.vocabulary = vocabulary;
    this.grammar = grammar;
    this.mostReviewWords = most_review_words;
    this.packs = packs;
    this.options ??= chosen;
  }

  async choose(change: Partial<StoryOptions>) {
    if (!this.options) return;
    const options = { ...this.options, ...change };
    this.options = options;
    let error = "";
    try {
      await saveStoryOptions(options);
    } catch (e) {
      error = String(e);
    }
    // A later choice may have been made meanwhile.
    if (this.options === options) this.optionsError = error;
  }

  get canWrite() {
    return !this.writing && !!this.options && (!this.custom || this.customText.trim() !== "");
  }

  /** Shows the story when it is ready, unless the user has gone to another chat by then. */
  async write() {
    if (!this.canWrite || !this.options) return;
    const { custom } = this;
    this.storyError = "";
    this.writing = true;
    let chat: Chat;
    try {
      chat = await getStory(this.options, custom ? this.customText : undefined);
    } catch (error) {
      this.storyError = String(error);
      return;
    } finally {
      // Before the list is read, or the user could go back to wait for a story that is here.
      this.writing = false;
    }
    if (custom) {
      // The text was for this one story.
      this.custom = false;
      this.customText = "";
    }
    this.#chats.set(chat.id, new LiveChat(chat));
    if (this.showing === "new") this.showing = chat.id;
    await this.list();
    const day = this.days.find((day) => day.chats.some(({ id }) => id === chat.id));
    if (day) this.collapsed.delete(day.date);
  }

  async prepareStudy() {
    this.studyError = "";
    try {
      await prepareStudy();
      this.studyReady = true;
      // Switching the mode off and on asks again, so an earlier request may have failed meanwhile.
      this.studyError = "";
    } catch (error) {
      if (!this.studyReady) this.studyError = String(error);
    }
  }
}
