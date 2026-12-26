<script lang="ts">
  import {
    getSpending,
    type Period,
    type Series,
    type Spending,
    type Split,
    type Totals,
  } from "./api";

  let { onback }: { onback: () => void } = $props();

  const periods: { value: Period; label: string; range: string }[] = [
    { value: "day", label: "Day", range: "Last 30 days" },
    { value: "week", label: "Week", range: "Last 12 weeks" },
    { value: "month", label: "Month", range: "Last 12 months" },
  ];
  const splits: { value: Split; label: string }[] = [
    { value: "none", label: "Nothing" },
    { value: "model", label: "Model" },
    { value: "action", label: "Action" },
    { value: "context", label: "Context" },
  ];

  let period = $state<Period>("day");
  let split = $state<Split>("none");
  /** Null for all of them. */
  let context = $state<string | null>(null);
  // Kept with the choices it was made for, so the old chart stays right until a new one arrives.
  let shown = $state<{ data: Spending; period: Period; split: Split; context: string | null }>();
  let error = $state("");
  let active = $state<number>();
  // The one bar that Tab reaches. Arrow keys move between them.
  let tabStop = $state(0);
  let latest = 0;

  async function load(period: Period, split: Split, context: string | null) {
    const request = ++latest;
    try {
      const data = await getSpending(period, split, context);
      if (request !== latest) return;
      shown = { data, period, split, context };
      error = "";
      active = undefined;
      tabStop = data.bars.length - 1;
    } catch (e) {
      if (request === latest) error = String(e);
    }
  }

  $effect(() => {
    load(period, split, context);
  });

  const top = $derived(shown?.data.ticks.at(-1) || 1);
  const range = $derived(periods.find((p) => p.value === shown?.period)?.range);

  /** At least cents, and at least two digits that aren't leading zeros. */
  function money(dollars: number) {
    // Rounded first, because 0.0999 needs only as many decimals as 0.10.
    const rounded = Number(dollars.toPrecision(2));
    const digits = rounded > 0 && rounded < 1 ? 1 - Math.floor(Math.log10(rounded)) : 2;
    return `$${dollars.toFixed(Math.min(Math.max(digits, 2), 8))}`;
  }

  /** All labels on the axis get as many decimals as its step needs. */
  function tickLabel(tick: number, step: number) {
    if (tick === 0) return "$0";
    const digits = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
    return `$${tick.toFixed(digits === 1 ? 2 : digits)}`;
  }

  /** Doesn't pass off an unknown cost as $0.00. */
  const amount = (totals: Totals) =>
    totals.requests > 0 && totals.unknown === totals.requests ? "unknown" : money(totals.cost);

  const capitalized = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

  const contextChoices = (contexts: string[]) => [
    { value: "", label: "Everything" },
    ...contexts.map((name) => ({ value: name, label: capitalized(name) })),
  ];

  const plural = (count: number) => `${count} ${count === 1 ? "request" : "requests"}`;

  const unknown = ({ unknown }: Totals) =>
    unknown === 0 ? "" : `cost of ${unknown} unknown`;

  /** For a part of a bar, where there is no line of details. */
  const alsoUnknown = ({ requests, unknown }: Totals) =>
    unknown > 0 && unknown < requests ? ` + ${unknown} unknown` : "";

  const details = (totals: Totals) =>
    [plural(totals.requests), unknown(totals)].filter(Boolean).join(", ");

  function format(start: string, options: Intl.DateTimeFormatOptions) {
    const [year, month, day] = start.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString("en-US", options);
  }

  function fullName(start: string, period: Period) {
    if (period === "month") return format(start, { month: "long", year: "numeric" });
    const day = format(start, { month: "short", day: "numeric", year: "numeric" });
    return period === "week" ? `Week of ${day}` : day;
  }

  /** Blank for most days and weeks, to leave room. */
  function axisLabel(start: string, index: number, count: number, period: Period) {
    if (period === "month") return format(start, { month: "short" });
    const every = period === "day" ? 5 : 2;
    if ((count - 1 - index) % every !== 0) return "";
    return format(start, { month: "short", day: "numeric" });
  }

  const color = (series: Series) =>
    shown?.split === "none"
      ? "var(--accent)"
      : `var(--series-${series.color === null ? "other" : series.color + 1})`;

  const seriesName = (series: Series) =>
    series.name ?? (shown?.split === "none" ? "Everything" : "Other");

  function onkeydown(event: KeyboardEvent, index: number, count: number) {
    const target = {
      ArrowLeft: index - 1,
      ArrowRight: index + 1,
      Home: 0,
      End: count - 1,
    }[event.key];
    if (target === undefined) return;
    event.preventDefault();
    const bars = (event.currentTarget as HTMLElement).parentElement?.children;
    (bars?.[Math.min(Math.max(target, 0), count - 1)] as HTMLElement | undefined)?.focus();
  }
</script>

{#snippet choices(legend: string, options: { value: string; label: string }[], value: string, choose: (value: string) => void)}
  <fieldset>
    <legend>{legend}</legend>
    {#each options as option}
      <label class={{ chosen: option.value === value }}>
        <input
          type="radio"
          name={legend}
          checked={option.value === value}
          onchange={() => choose(option.value)}
        />
        {option.label}
      </label>
    {/each}
  </fieldset>
{/snippet}

<main>
  <header>
    <button onclick={onback}>← Back</button>
  </header>

  <div class="column">
    <h1>Spending</h1>

    {#if error}
      <div class="error" role="alert">
        <p>{error}</p>
        <button onclick={() => load(period, split, context)}>Try again</button>
      </div>
    {/if}

    {#if shown?.data.made_up}
      <p class="muted">These are made-up numbers, because the app is running without a model.</p>
    {/if}

    <!-- With one context chosen, the choices stay, as the way back to the others. -->
    {#if shown && shown.context === null && shown.data.all_time.requests === 0}
      <p>Nothing has been spent yet. Stories and replies will show up here.</p>
    {:else if shown}
      {const { data } = $derived(shown)}
      {const { bars, series, ticks } = $derived(data)}

      <div class="filters">
        {@render choices("Show by", periods, period, (value) => (period = value as Period))}
        {@render choices("Split by", splits, split, (value) => (split = value as Split))}
        {@render choices("Include", contextChoices(data.contexts), context ?? "", (value) => (context = value || null))}
      </div>

      <dl>
        {#each [{ label: range, totals: data.shown }, { label: "All time", totals: data.all_time }] as { label, totals }}
          <div>
            <dt>{label}</dt>
            <dd>{amount(totals)}</dd>
            <dd class="muted">{details(totals)}</dd>
          </div>
        {/each}
      </dl>

      <section class="card" aria-label="Chart of spending">
        {#if shown.split !== "none"}
          <ul class="legend">
            {#each series as item}
              <li><span class="swatch" style:background={color(item)}></span>{seriesName(item)}</li>
            {/each}
          </ul>
        {/if}

        <div class="chart">
          <div class="axis" aria-hidden="true">
            <!-- Holds the axis open to the width of its widest label. -->
            <span class="sizer">{tickLabel(top, ticks[1] ?? 1)}</span>
            {#each ticks as tick}
              <span class="tick" style:bottom="{(tick / top) * 100}%">
                {tickLabel(tick, ticks[1] ?? 1)}
              </span>
            {/each}
          </div>

          <div class="plot">
            {#each ticks as tick}
              <div class={["line", { base: tick === 0 }]} style:bottom="{(tick / top) * 100}%"></div>
            {/each}
            <div class="bars" role="group" aria-label="Spending over time">
              {#each bars as bar, index (bar.start)}
                <button
                  type="button"
                  class={["slot", { active: active === index }]}
                  tabindex={index === tabStop ? 0 : -1}
                  aria-label="{fullName(bar.start, shown.period)}: {amount(bar.total)}, {details(
                    bar.total,
                  )}"
                  onpointerenter={() => (active = index)}
                  onpointerleave={() => (active = undefined)}
                  onfocus={() => (active = tabStop = index)}
                  onblur={() => (active = undefined)}
                  onkeydown={(event) => onkeydown(event, index, bars.length)}
                >
                  {#if bar.total.unknown > 0}
                    <span class="mark">?</span>
                  {/if}
                  <span
                    class={["bar", { some: bar.total.cost > 0 }]}
                    style:height="{(bar.total.cost / top) * 100}%"
                  >
                    {#each bar.parts as part, i}
                      {#if part.cost > 0}
                        <span
                          class="part"
                          style:flex-grow={part.cost / bar.total.cost}
                          style:background={color(series[i])}
                        ></span>
                      {/if}
                    {/each}
                  </span>
                </button>
              {/each}
            </div>

            {#if active !== undefined && bars[active]}
              {const bar = $derived(bars[active])}
              {const middle = $derived(((active + 0.5) / bars.length) * 100)}
              <div class={["beside", { left: middle > 50 }]} aria-hidden="true">
                <!-- Reaches from the edge to the bar, and shrinks if the tooltip needs the room. -->
                <div class="spacer" style:flex-basis="{middle > 50 ? 100 - middle : middle}%"></div>
                <div class="tooltip">
                  <div class="muted">{fullName(bar.start, shown.period)}</div>
                  <strong>{amount(bar.total)}</strong>
                  <div class="muted">{details(bar.total)}</div>
                  {#if shown.split !== "none"}
                    {#each bar.parts as part, i}
                      {#if part.requests > 0}
                        <div class="row">
                          <span class="key" style:background={color(series[i])}></span>
                          <strong>{amount(part)}{alsoUnknown(part)}</strong>
                          <span class="muted name">{seriesName(series[i])}</span>
                        </div>
                      {/if}
                    {/each}
                  {/if}
                </div>
              </div>
            {/if}
          </div>

          <div class="dates" aria-hidden="true">
            {#each bars as bar, index (bar.start)}
              <span><span>{axisLabel(bar.start, index, bars.length, shown.period)}</span></span>
            {/each}
          </div>
        </div>
        {#if data.shown.unknown > 0}
          <p class="note muted">? marks requests whose cost is unknown.</p>
        {/if}
      </section>

      <details>
        <summary>Show as a table</summary>
        <div class="table">
          <table>
            <thead>
              <tr>
                <th scope="col">{periods.find((p) => p.value === shown?.period)?.label}</th>
                <th scope="col">Total</th>
                {#each data.contexts as name}
                  {#if shown.context === null || shown.context === name}
                    <th scope="col">{capitalized(name)}</th>
                  {/if}
                {/each}
                <!-- The contexts are already there. -->
                {#if shown.split !== "none" && shown.split !== "context"}
                  {#each series as item}
                    <th scope="col">{seriesName(item)}</th>
                  {/each}
                {/if}
                <th scope="col">Requests</th>
                <th scope="col">Unknown cost</th>
              </tr>
            </thead>
            <tbody>
              {#each [...bars].reverse() as bar (bar.start)}
                <tr>
                  <th scope="row">{fullName(bar.start, shown.period)}</th>
                  <td>{amount(bar.total)}</td>
                  {#each data.contexts as name, i}
                    {#if shown.context === null || shown.context === name}
                      <td>{amount(bar.contexts[i])}{alsoUnknown(bar.contexts[i])}</td>
                    {/if}
                  {/each}
                  {#if shown.split !== "none" && shown.split !== "context"}
                    {#each bar.parts as part}
                      <td>{amount(part)}{alsoUnknown(part)}</td>
                    {/each}
                  {/if}
                  <td>{bar.total.requests}</td>
                  <td>{bar.total.unknown}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </details>
    {/if}
  </div>
</main>

<style>
  /* Chosen to stay distinguishable with color blindness, in this order. */
  main {
    --series-1: #257de0;
    --series-2: #f47230;
    --series-3: #00b894;
    --series-4: #f2a600;
    --series-5: #ee7fac;
    --series-6: #008a17;
    --series-7: #6a4ce2;
    --series-8: #ec4647;
    --series-other: #858075;
  }

  @media (prefers-color-scheme: dark) {
    main {
      --series-1: #338ced;
      --series-2: #e76624;
      --series-3: #00a888;
      --series-4: #d28e05;
      --series-5: #e24d8b;
      --series-6: #0aac23;
      --series-7: #9887ef;
      --series-8: #eb6263;
      --series-other: #858b87;
    }
  }

  header {
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--line);
  }

  .column {
    max-width: 56rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  h1 {
    margin: 0 0 1rem;
    font-size: 1.5rem;
    font-weight: 600;
  }

  .muted {
    color: var(--muted);
  }

  .error {
    color: var(--error);
    overflow-wrap: anywhere;
    margin-bottom: 1rem;
  }

  .error p {
    margin: 0 0 0.5rem;
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem 2rem;
  }

  fieldset {
    display: flex;
    align-items: center;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    float: left;
    margin-right: 0.75rem;
    padding: 0;
    color: var(--muted);
  }

  label {
    position: relative;
    padding: 0.25rem 0.75rem;
    border: 1px solid var(--control-line);
    background: var(--surface);
    cursor: pointer;
  }

  label + label {
    margin-left: -1px;
  }

  label:first-of-type {
    border-radius: 0.375rem 0 0 0.375rem;
  }

  label:last-of-type {
    border-radius: 0 0.375rem 0.375rem 0;
  }

  label.chosen {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }

  label:focus-within {
    z-index: 1;
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem 3rem;
    margin: 1.5rem 0;
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
  }

  dd:not(.muted) {
    font-size: 1.75rem;
    font-weight: 600;
    line-height: 1.2;
  }

  .card {
    padding: 1.25rem 1.5rem 0.75rem 1rem;
    border: 1px solid var(--line);
    border-radius: 0.5rem;
    background: var(--surface);
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1.25rem;
    margin: 0 0 1.25rem;
    padding: 0;
    list-style: none;
    font-size: 0.875rem;
  }

  .legend li {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }

  .swatch {
    width: 0.75rem;
    height: 0.75rem;
    border-radius: 0.125rem;
  }

  .chart {
    display: grid;
    grid-template-columns: auto 1fr;
    grid-template-rows: 15rem auto;
    column-gap: 0.5rem;
    font-size: 0.8125rem;
  }

  .axis {
    position: relative;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .sizer {
    visibility: hidden;
  }

  .tick {
    position: absolute;
    right: 0;
    line-height: 1;
    transform: translateY(50%);
  }

  .plot {
    position: relative;
  }

  .line {
    position: absolute;
    inset-inline: 0;
    border-top: 1px solid var(--line);
  }

  .line.base {
    border-color: var(--control-line);
  }

  .bars {
    position: absolute;
    inset: 0;
    display: flex;
  }

  .slot {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    min-width: 0;
    height: 100%;
    padding: 0 1px;
    border: 0;
    border-radius: 0;
    background: none;
    cursor: default;
  }

  .slot.active {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }

  .bar {
    display: flex;
    flex: none;
    flex-direction: column-reverse;
    width: 100%;
    max-width: 1.5rem;
    border-radius: 4px 4px 0 0;
    overflow: hidden;
  }

  /* However little it was, it should be visible. */
  .bar.some {
    min-height: 2px;
  }

  .part {
    position: relative;
    flex-basis: 0;
    min-height: 0;
  }

  /* A gap between parts that takes no height from the bar, and never hides a thin part. */
  .part + .part::after {
    position: absolute;
    inset: auto 0 0;
    height: min(2px, 30%);
    background: var(--surface);
    content: "";
  }

  .mark {
    color: var(--muted);
    font-size: 0.75rem;
    line-height: 1.2;
  }

  .note {
    margin: 0.25rem 0 0;
    font-size: 0.8125rem;
  }

  .dates {
    display: flex;
    grid-column: 2;
    height: 1.75rem;
    color: var(--muted);
  }

  .dates > span {
    display: flex;
    flex: 1;
    align-items: flex-end;
    justify-content: center;
    width: 0;
    white-space: nowrap;
  }

  .beside {
    position: absolute;
    inset: 0;
    z-index: 1;
    display: flex;
    align-items: flex-start;
    pointer-events: none;
  }

  .beside.left {
    flex-direction: row-reverse;
  }

  .spacer {
    min-width: 0;
  }

  .tooltip {
    flex: none;
    max-width: 100%;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--control-line);
    border-radius: 0.375rem;
    background: var(--surface);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }

  .row strong {
    flex: none;
  }

  /* Only wraps if it is wider than the whole chart. */
  .name {
    overflow-wrap: anywhere;
  }

  .key {
    flex: none;
    width: 0.75rem;
    height: 3px;
  }

  details {
    margin-top: 1rem;
  }

  summary {
    cursor: pointer;
  }

  .table {
    margin-top: 0.5rem;
    overflow-x: auto;
  }

  table {
    border-collapse: collapse;
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: 0.25rem 1.25rem 0.25rem 0;
    border-bottom: 1px solid var(--line);
    text-align: right;
    white-space: nowrap;
  }

  th {
    font-weight: 600;
  }

  th:first-child {
    text-align: left;
  }

  tbody th {
    font-weight: normal;
  }
</style>
