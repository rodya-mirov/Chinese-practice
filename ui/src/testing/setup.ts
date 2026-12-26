import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect } from "vitest";
import { setNarrow, unexpected } from "./backend";

// jsdom has no layout, so it leaves this out.
Element.prototype.scrollIntoView = () => {};

// Nor has it media queries. Without this, the window counts as wide.
beforeEach(() => setNarrow(false));

afterEach(() => {
  clearMocks();
  // Screens show a failed command as an ordinary error, which a test could miss.
  expect(unexpected.splice(0)).toEqual([]);
});
