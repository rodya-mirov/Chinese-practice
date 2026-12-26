import { SvelteMap, SvelteSet } from "svelte/reactivity";
import {
  getStory,
  listChats,
  openChat,
  prepareStudy,
  retry,
  sendMessage,
  takeBack,
  type Chat,
  type Day,
  type Message,
} from "./api";

/** A chat that has been opened. It lives on while another chat or page is shown. */
export class LiveChat {
  readonly id: string;
  readonly title: string;
  readonly text: string;
  messages = $state<Message[]>([]);
  /** Whether the last message has no reply yet. */
  unanswered = $state(false);
  waiting = $state(false);
  /** Why there is no reply, if it is known. */
  error = $state("");
  /** What has been typed but not sent. */
  draft = $state("");
  /** How far down it was read. Undefined to start at the newest message. */
  scroll: number | undefined;
  #takingBack = false;

  constructor({ id, title, text, messages, unanswered }: Chat) {
    this.id = id;
    this.title = title;
    this.text = text;
    this.messages = messages;
    this.unanswered = unanswered;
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

  /** The id of the chat on screen, or "new" for the story being written. */
  showing = $state<string>();
  openError = $state("");
  /** Whether a story is being written. There is only ever one at a time. */
  writing = $state(false);
  storyError = $state("");

  /** Whether the sidebar is open, where there is room for it beside the text. */
  sidebar = $state(true);

  // Study mode, which carries over from chat to chat.
  study = $state(false);
  studyReady = $state(false);
  studyError = $state("");

  #chats = new SvelteMap<string, LiveChat>();

  /** The chat on screen, once it has been read. */
  get chat() {
    return this.showing === undefined ? undefined : this.#chats.get(this.showing);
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

  /** Shows the story when it is ready, unless the user has gone to another chat by then. */
  async newStory() {
    if (this.writing) return;
    this.showing = "new";
    this.storyError = "";
    this.writing = true;
    let chat: Chat;
    try {
      chat = await getStory();
    } catch (error) {
      this.storyError = String(error);
      return;
    } finally {
      // Before the list is read, or the user could go back to wait for a story that is here.
      this.writing = false;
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
