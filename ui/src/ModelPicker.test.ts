import { render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import App from "./App.svelte";
import { fakeBackend, models } from "./testing/backend";

const [haiku, sonnet] = models;
const dropdown = () => screen.getByRole<HTMLSelectElement>("combobox", { name: "Model" });
const messageBox = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Your message" });

async function openChat() {
  const user = userEvent.setup();
  render(App);
  await user.click(screen.getByRole("button", { name: "Get story" }));
  await screen.findByRole("heading", { name: "小猫" });
  await waitFor(() => expect(dropdown().value).toBe(haiku.id));
  return user;
}

test("the chosen model is passed on, and shown on the next screen too", async () => {
  const calls = fakeBackend();
  const user = userEvent.setup();
  render(App);
  await waitFor(() => expect(dropdown().value).toBe(haiku.id));

  await user.selectOptions(dropdown(), sonnet.name);
  await user.click(screen.getByRole("button", { name: "Get story" }));

  await waitFor(() => expect(dropdown().value).toBe(sonnet.id));
  expect(calls("choose_model")).toEqual([{ id: sonnet.id }]);
});

test("a failed change goes back to the model in use", async () => {
  fakeBackend({
    choose_model: () => {
      throw "unknown model";
    },
  });
  const user = userEvent.setup();
  render(App);
  await waitFor(() => expect(dropdown().value).toBe(haiku.id));

  await user.selectOptions(dropdown(), sonnet.name);

  expect((await screen.findByRole("alert")).textContent).toBe("unknown model");
  await waitFor(() => expect(dropdown().value).toBe(haiku.id));
});

test("choosing a model in the chat returns the focus to the message box", async () => {
  fakeBackend();
  const user = await openChat();

  await user.selectOptions(dropdown(), sonnet.name);

  expect(document.activeElement).toBe(messageBox());
});

test("typing in the chat after closing the dropdown unchanged goes to the message box", async () => {
  const calls = fakeBackend();
  const user = await openChat();
  dropdown().focus();

  await user.keyboard("ca");

  expect(messageBox().value).toBe("ca");
  expect(calls("choose_model")).toEqual([]);
});
