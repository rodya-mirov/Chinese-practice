import { invoke } from "@tauri-apps/api/core";

export interface Story {
  title: string;
  text: string;
}

export const getStory = () => invoke<Story>("get_story");
export const sendMessage = (text: string) => invoke<string>("send_message", { text });
export const quit = () => invoke("quit");

/** Only whether a key is saved. The key itself never comes back to the interface. */
export const hasApiKey = () => invoke<boolean>("has_api_key");
export const saveApiKey = (key: string) => invoke("save_api_key", { key });
export const removeApiKey = () => invoke("remove_api_key");
