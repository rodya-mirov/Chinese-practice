<script module lang="ts">
  // Lines on a 24 by 24 grid.
  const icons = {
    sidebar: "M4 5h16v14H4zM9.5 5v14",
    plus: "M12 5v14M5 12h14",
    words: "M12 7c-2-1.7-5-2.2-8-1.7v12.4c3-.5 6 0 8 1.8 2-1.8 5-2.3 8-1.8V5.3C17 4.8 14 5.3 12 7zM12 7v12.5",
    settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4M9 15a2 2 0 1 0 0 4 2 2 0 0 0 0-4",
    quit: "M12 4v8M7.5 7a7 7 0 1 0 9 0",
    warning: "M12 4 3 19h18zM12 10v4M12 16.5v.5",
    check: "m5 12.5 4.5 4.5L19 7.5",
    down: "m7 10 5 5 5-5",
    info: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M12 11v5.5M12 7.5v.5",
  };
  export type IconName = keyof typeof icons;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg viewBox="0 0 24 24" aria-hidden="true"><path d={icons[name]} /></svg>

<style>
  svg {
    display: block;
    flex: none;
    width: 1.25rem;
    height: 1.25rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
