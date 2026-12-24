import { invoke } from "@tauri-apps/api/core";

export interface Story {
  title: string;
  text: string;
}

export const getStory = () => invoke<Story>("get_story");
export const sendMessage = (text: string) => invoke<string>("send_message", { text });
export const quit = () => invoke("quit");
