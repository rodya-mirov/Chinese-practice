/** Moves the focus between the bars of a chart, of which Tab reaches only one. */
export function moveFocus(event: KeyboardEvent, index: number, count: number) {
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
