// Keyboard stepping in the sidebar period lists: which key Up / Down moves to. Pure, so the
// edge cases (ends of the list, a selection the list does not show) are tested apart from
// the DOM.

/** The step an unmodified Up / Down key asks for, or null for any other key. */
export function arrowStep(e: {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): 1 | -1 | null {
  if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return null;
  if (e.key === "ArrowDown") return 1;
  if (e.key === "ArrowUp") return -1;
  return null;
}

/**
 * The key one row below (`delta` 1) or above (-1) `current` in `keys`, or null at the ends.
 *
 * `keys` are period keys (dates, ISO weeks, months) sorted either way. When `current` is not
 * in the list (a hidden ignored day, or a period picked on the calendar without sessions),
 * the step starts from where it would sit; with no current at all it starts at the top.
 */
export function stepKey(keys: string[], current: string, delta: 1 | -1): string | null {
  if (keys.length === 0) return null;
  const at = keys.indexOf(current);
  if (at >= 0) return keys[at + delta] ?? null;
  if (!current) return keys[0];
  // The app lists newest first; a single row is taken as such.
  const descending = keys[0] >= keys[keys.length - 1];
  const before = (key: string) => (descending ? key > current : key < current);
  // Rows above the gap where `current` would sit.
  let gap = 0;
  while (gap < keys.length && before(keys[gap])) gap++;
  return keys[delta === 1 ? gap : gap - 1] ?? null;
}
