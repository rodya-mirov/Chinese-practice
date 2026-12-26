import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect } from "vitest";
import { unexpected } from "./backend";

// jsdom has no layout, so it leaves this out.
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  clearMocks();
  // Screens show a failed command as an ordinary error, which a test could miss.
  expect(unexpected.splice(0)).toEqual([]);
});
