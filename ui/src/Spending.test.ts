import { render, screen } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import type { Spending as Data, Totals } from "./api";
import Spending from "./Spending.svelte";
import { fakeBackend } from "./testing/backend";

const nothing: Totals = { cost: 0, requests: 0, unknown: 0 };
const some: Totals = { cost: 0.25, requests: 3, unknown: 0 };

/** Everything spent so far is actual usage. */
function spending({ context }: { context: string | null }): Data {
  const total = context === "test usage" ? nothing : some;
  return {
    bars: [{ start: "2026-12-24", total, parts: [total], contexts: [total, nothing] }],
    series: [{ name: null, color: null }],
    ticks: [0, 0.5],
    shown: total,
    all_time: total,
    contexts: ["actual usage", "test usage"],
    made_up: false,
  };
}

const choice = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });

test("each choice asks for the numbers that match all of them", async () => {
  const calls = fakeBackend({ get_spending: spending });
  const user = userEvent.setup();
  render(Spending, { onback: () => {} });

  await user.click(await screen.findByRole("radio", { name: "Week" }));
  await user.click(choice("Model"));
  await user.click(choice("Actual usage"));
  await user.click(choice("Everything"));

  expect(calls("get_spending")).toEqual([
    { period: "day", split: "none", context: null },
    { period: "week", split: "none", context: null },
    { period: "week", split: "model", context: null },
    { period: "week", split: "model", context: "actual usage" },
    { period: "week", split: "model", context: null },
  ]);
});

test("a context with nothing in it keeps the way back", async () => {
  fakeBackend({ get_spending: spending });
  const user = userEvent.setup();
  render(Spending, { onback: () => {} });
  await user.click(await screen.findByRole("radio", { name: "Test usage" }));
  expect(await screen.findAllByText("0 requests")).toHaveLength(2);

  await user.click(choice("Everything"));

  expect(await screen.findAllByText("3 requests")).toHaveLength(2);
  expect(choice("Everything").checked).toBe(true);
});
