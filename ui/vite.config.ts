import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  // Keeps Vite from wiping Rust compiler output in `cargo tauri dev`.
  clearScreen: false,
  // Must match devUrl in src-tauri/tauri.conf.json.
  server: { port: 1420, strictPort: true },
  test: { environment: "jsdom", setupFiles: ["src/testing/setup.ts"] },
});
