import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import App from "./App.svelte";
import { fakeBackend } from "./testing/backend";

const dictionary = {
  name: "Dictionary",
  used_for: "Words.",
  url: "https://dictionary.test",
  license: "Free",
  license_url: "https://license.test",
  notice: "You may use it.",
};

test("settings leads to the credits, whose links are opened by the app, and back", async () => {
  const calls = fakeBackend({
    get_language_data: () => ({ state: "ready" }),
    get_credits: () => ({
      language: [dictionary],
      libraries: [{ ...dictionary, name: "Library", license_url: null, notice: null }],
    }),
    open_link: () => null,
  });
  const user = userEvent.setup();
  render(App);
  await user.click(screen.getByRole("button", { name: "Settings" }));
  await user.click(screen.getByRole("button", { name: "Acknowledgements" }));

  await user.click(await screen.findByRole("link", { name: "Dictionary" }));
  await user.click(screen.getByRole("link", { name: "Free" }));
  expect(calls("open_link")).toEqual([
    { url: "https://dictionary.test" },
    { url: "https://license.test" },
  ]);
  screen.getByText("You may use it.");
  screen.getByRole("link", { name: "Library" });

  await user.click(screen.getByRole("button", { name: "← Back" }));
  screen.getByRole("heading", { name: "Settings" });
});
