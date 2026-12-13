// Pure layout for the year in review: the heat map grid, the busiest month, the cover seal's
// sexagenary name, whether the December/January notice shows, the closing's numbers, the
// projects a narrative item cites, and which arrow keys step between cards.

import { activityLevel, mondayOf, shiftDate } from "../../dates";
import type { MonthAnchor, YearDay, YearMonth, YearStats } from "../../types";

export interface HeatCell {
  date: string;
  minutes: number;
  /** 0 (none) to 4. */
  level: number;
  /** A day of the year before its data starts: drawn as an empty outline. */
  beforeData: boolean;
  /** Padding before 1 January or after 31 December in the first and last column. */
  outsideYear: boolean;
}

/** The year as week columns, Monday first, each of seven cells. */
export function heatColumns(
  year: number,
  days: YearDay[],
  dataSince: string | null,
): HeatCell[][] {
  const minutes = new Map(days.map((d) => [d.date, d.activeMinutes]));
  const max = Math.max(60, ...days.map((d) => d.activeMinutes));
  const first = `${year}-01-01`;
  const last = `${year}-12-31`;
  const columns: HeatCell[][] = [];
  for (let monday = mondayOf(first); monday <= last; monday = shiftDate(monday, 7)) {
    const column: HeatCell[] = [];
    for (let i = 0; i < 7; i++) {
      const date = shiftDate(monday, i);
      const m = minutes.get(date) ?? 0;
      const outsideYear = date < first || date > last;
      column.push({
        date,
        minutes: m,
        level: activityLevel(m, max),
        beforeData: !outsideYear && dataSince !== null && date < dataSince,
        outsideYear,
      });
    }
    columns.push(column);
  }
  return columns;
}

/** The index of the first week column of each month, for the heat map's month labels. */
export function monthStarts(columns: HeatCell[][]): { month: number; column: number }[] {
  const out: { month: number; column: number }[] = [];
  columns.forEach((col, i) => {
    const firstOfMonth = col.find((c) => !c.outsideYear && c.date.endsWith("-01"));
    if (firstOfMonth) out.push({ month: Number(firstOfMonth.date.slice(5, 7)), column: i });
  });
  return out;
}

/** The month with the most active time; ties go to the earlier month. */
export function busiestMonth(months: YearMonth[]): YearMonth | null {
  let best: YearMonth | null = null;
  for (const m of months) {
    if (m.activeMinutes > 0 && (!best || m.activeMinutes > best.activeMinutes)) best = m;
  }
  return best;
}

/**
 * The year's sexagenary name (2026 → 丙午), from the ten stems and twelve branches as strings
 * (they live in the locale files, the only source files that hold Chinese).
 */
export function sexagenaryName(year: number, stems: string, branches: string): string {
  const s = Array.from(stems);
  const b = Array.from(branches);
  const mod = (n: number, k: number) => ((n % k) + k) % k;
  return s[mod(year - 4, 10)] + b[mod(year - 4, 12)];
}

/**
 * The year the December/January notice is about, or null when it should not show: from
 * 1 December to 31 January, once per year (`dismissed` is the last year dismissed), and only
 * for a year with activity.
 */
export function noticeYear(today: string, dismissed: string | null, years: number[]): number | null {
  const month = Number(today.slice(5, 7));
  const thisYear = Number(today.slice(0, 4));
  const year = month === 12 ? thisYear : month === 1 ? thisYear - 1 : null;
  if (year === null || dismissed === String(year) || !years.includes(year)) return null;
  return year;
}

/** The numbers the closing sentence uses when there is no narrative. */
export interface ClosingNumbers {
  year: number;
  hours: number;
  days: number;
  projects: number;
  sessions: number;
}

export function closingNumbers(y: YearStats): ClosingNumbers {
  return {
    year: y.year,
    hours: Math.round(y.activeMinutes / 60),
    days: y.activeDays,
    projects: y.projectsActive,
    sessions: y.sessions,
  };
}

/** Active minutes as whole hours for the big numerals; under an hour, minutes. */
export function bigDuration(minutes: number): { value: number; unit: "h" | "m" } {
  return minutes < 60 ? { value: minutes, unit: "m" } : { value: Math.round(minutes / 60), unit: "h" };
}

/** The names of the projects an item cites, each once, in the order it cites them. Projects
 *  missing from `names` (renamed away or deleted since) are left out. */
export function citedProjects(anchors: MonthAnchor[], names: Map<number, string>): string[] {
  const seen = new Set<number>();
  const out: string[] = [];
  for (const a of anchors) {
    if (seen.has(a.projectId)) continue;
    seen.add(a.projectId);
    const name = names.get(a.projectId);
    if (name) out.push(name);
  }
  return out;
}

/** The card step for an arrow key without modifiers: Up and Left go back, Down and Right go on. */
export function cardKeyStep(e: {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): 1 | -1 | null {
  if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return null;
  if (e.key === "ArrowDown" || e.key === "ArrowRight") return 1;
  if (e.key === "ArrowUp" || e.key === "ArrowLeft") return -1;
  return null;
}
