<script lang="ts" module>
  /** What the user chose, if anything. Kept until the app is quit. */
  let choice = $state<boolean>();
</script>

<script lang="ts">
  import type { Outlook, ReviewGroup } from "./api";
  import { moveFocus } from "./bars";

  let {
    outlook,
    noun,
    group,
    onchoose,
  }: {
    outlook: Outlook;
    /** What one of those counted is called. */
    noun: string;
    /** The one whose words are listed. */
    group: ReviewGroup | null;
    /** Null for all words. */
    onchoose: (group: ReviewGroup | null) => void;
  } = $props();

  const nouns = $derived(`${noun}s`);
  const capital = $derived(nouns[0].toUpperCase() + nouns.slice(1));

  let height = $state(window.innerHeight);
  // In a low window, the list needs the room more.
  const unfolded = $derived(choice ?? height >= 640);

  const counts = $derived([
    { group: "new", label: "New", words: outlook.new },
    { group: "due", label: "Due now", words: outlook.due },
    { group: "week", label: "Next 7 days", words: outlook.week },
    { group: "later", label: "Later", words: outlook.later },
  ] as const);

  const days = $derived(outlook.days);
  const most = $derived(Math.max(...days.map((day) => day.words)));
  const chosenDay = $derived(typeof group === "object" ? group?.day : undefined);
  // The one bar that Tab reaches. Arrow keys move between them.
  let tabStop = $state(0);

  const number = (n: number) => n.toLocaleString("en-US");

  function format(date: string, options: Intl.DateTimeFormatOptions) {
    const [year, month, day] = date.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString("en-US", options);
  }

  const fullName = (date: string) =>
    format(date, { weekday: "long", month: "long", day: "numeric" });

  const describe = ({ date, words }: Outlook["days"][number]) =>
    `${fullName(date)}: ${number(words)} ${words === 1 ? noun : nouns} due`;
</script>

<svelte:window bind:innerHeight={height} />

<section aria-label="Reviews">
  <div class="counts" role="group" aria-label="{capital} by next review">
    {#each counts as count (count.group)}
      {const chosen = $derived(group === count.group)}
      <button aria-pressed={chosen} onclick={() => onchoose(chosen ? null : count.group)}>
        <strong>{number(count.words)}</strong>
        {count.label}
      </button>
    {/each}
  </div>

  <details open={unfolded}>
    <summary
      onclick={(event) => {
        event.preventDefault();
        choice = !unfolded;
      }}>Coming up in the next {days.length} days</summary>
    {#if most > 0}
      <div class="bars" role="group" aria-label="{capital} that come due each day">
        {#each days as day, index (day.date)}
          {const chosen = $derived(chosenDay === day.date)}
          <button
            aria-pressed={chosen}
            aria-label={describe(day)}
            title={describe(day)}
            tabindex={index === tabStop ? 0 : -1}
            onfocus={() => (tabStop = index)}
            onkeydown={(event) => moveFocus(event, index, days.length)}
            onclick={() => onchoose(chosen ? null : { day: day.date })}
          >
            <span class="plot">
              {#if day.words > 0}
                <span class="number">{number(day.words)}</span>
                <span class="bar" style:height="{(day.words / most) * 100}%"></span>
              {/if}
            </span>
            <span class="date">
              {format(day.date, { weekday: "short" })}<br />{format(day.date, { day: "numeric" })}
            </span>
          </button>
        {/each}
      </div>
    {:else}
      <p>Nothing comes due in these days. New {nouns} can be reviewed at any time.</p>
    {/if}
  </details>
</section>

<style>
  section {
    padding: 0.75rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .counts {
    display: flex;
    gap: 0.5rem;
  }

  .counts button {
    flex: 1;
    max-width: 11rem;
    padding: 0.35rem 0.75rem;
    font-size: 0.8125rem;
    text-align: left;
  }

  .counts strong {
    display: block;
    font-size: 1.25rem;
    font-weight: 600;
    line-height: 1.2;
  }

  button[aria-pressed="true"] {
    background: var(--user);
  }

  .counts button[aria-pressed="true"] {
    border-color: var(--accent);
  }

  details {
    margin-top: 0.5rem;
    color: var(--muted);
    font-size: 0.8125rem;
  }

  summary {
    width: fit-content;
    cursor: pointer;
  }

  p {
    margin: 0.25rem 0 0;
  }

  .bars {
    display: flex;
    max-width: 50rem;
    margin-top: 0.25rem;
  }

  .bars button {
    flex: 1;
    min-width: 0;
    padding: 0 0 0.125rem;
    border: 0;
    border-radius: 0.25rem;
    color: inherit;
    font-size: 0.75rem;
    line-height: 1.25;
    text-align: center;
  }

  .bars button:not([aria-pressed="true"]) {
    background: none;
  }

  .bars button:hover:not([aria-pressed="true"]) {
    background: var(--hover);
  }

  .plot {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    height: 5rem;
    /* Room for the number above the tallest bar. */
    padding-top: 1rem;
    border-bottom: 1px solid var(--control-line);
  }

  .number {
    height: 0.9375rem;
    margin-top: -0.9375rem;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .bar {
    width: 100%;
    max-width: 1.5rem;
    /* However few there are, it should be visible. */
    min-height: 2px;
    border-radius: 4px 4px 0 0;
    background: var(--accent);
  }
</style>
