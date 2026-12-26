import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import App from "./App.svelte";
import LanguageData from "./LanguageData.svelte";
import { fakeBackend, later, settle } from "./testing/backend";

const ready = { state: "ready" };

test("data that is there needs nothing", async () => {
  const calls = fakeBackend({ get_language_data: () => ready });
  render(LanguageData);

  await screen.findByText("Downloaded.");
  expect(screen.queryByRole("button")).toBeNull();
  expect(calls("download_language_data")).toHaveLength(0);
});

test("a download that is running is followed to its end", async () => {
  const end = later();
  fakeBackend({
    get_language_data: () => ({ state: "downloading" }),
    download_language_data: () => end.promise,
  });
  render(LanguageData);
  await screen.findByText("Downloading…");

  end.resolve(ready);

  await screen.findByText("Downloaded.");
});

test("a failed download is explained, and tried again only when asked", async () => {
  const calls = fakeBackend({
    get_language_data: () => ({ state: "failed", message: "No internet." }),
    download_language_data: () => ready,
  });
  render(LanguageData);
  expect((await screen.findByRole("alert")).textContent).toBe("No internet.");
  await settle();
  expect(calls("download_language_data")).toHaveLength(0);

  await userEvent.setup().click(screen.getByRole("button", { name: "Try again" }));

  await screen.findByText("Downloaded.");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("settings shows it", async () => {
  fakeBackend({ get_language_data: () => ready });
  render(App);

  await userEvent.setup().click(screen.getByRole("button", { name: "Settings" }));

  await screen.findByRole("heading", { name: "Language data" });
  await screen.findByText("Downloaded.");
});
