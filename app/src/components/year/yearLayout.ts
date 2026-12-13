// Pure layout for the year in review: the heat map grid, the busiest month, the cover seal's
// sexagenary name, whether the December/January notice shows, the closing's numbers, what the
// weight and day cards say about the numbers, the day ring's shape, sentence templates with
// emphasised numbers, the chapters' shades, how a key project's portrait splits its items, the
// agents band and the shelf's colours, the projects a narrative item cites, and which arrow keys
// step between cards.

import { activityLevel, mondayOf, shiftDate } from "../../dates";
import type { MonthAnchor, YearDay, YearItem, YearMonth, YearStats } from "../../types";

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

/** Minutes as hours for a sentence: whole hours from ten up, one decimal below. */
export function sentenceHours(minutes: number): string {
  const h = minutes / 60;
  return h >= 10 ? String(Math.round(h)) : (Math.round(h * 10) / 10).toFixed(1);
}

/**
 * The year's sexagenary name (2026 → 丙午), from the ten stems and twelve branches as strings
 * (they live in the locale files, the only source files that hold Chinese).
 */
export function sexagenaryName(year: number, stems: string, branches: string): string | null {
  const s = Array.from(stems);
  const b = Array.from(branches);
  // A language without the cycle (empty strings) stamps no seal.
  if (s.length !== 10 || b.length !== 12) return null;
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

/** What the weight card says about the year's time: eight-hour working days and the average
 *  hours per active day (one decimal). */
export function weightFigures(y: Pick<YearStats, "activeMinutes" | "activeDays">): {
  workdays: number;
  perDay: number;
} {
  return {
    workdays: Math.round(y.activeMinutes / 480),
    perDay: y.activeDays > 0 ? Math.round((y.activeMinutes / 60 / y.activeDays) * 10) / 10 : 0,
  };
}

/** The `span` consecutive hours of the day (wrapping past midnight) holding the most time:
 *  its first hour, the hour it ends at, and its share in percent (whole). Ties go to the
 *  earliest start. Null when there is no time at all. */
export function workingWindow(
  hours: number[],
  span = 9,
): { start: number; end: number; pct: number } | null {
  const total = hours.reduce((a, b) => a + b, 0);
  if (total === 0 || hours.length !== 24) return null;
  let best = { start: 0, sum: -1 };
  for (let start = 0; start < 24; start++) {
    let sum = 0;
    for (let i = 0; i < span; i++) sum += hours[(start + i) % 24];
    if (sum > best.sum) best = { start, sum };
  }
  return { start: best.start, end: (best.start + span) % 24, pct: Math.round((best.sum / total) * 100) };
}

/** A sentence template split into text and placeholders: `"{0} days over {1}"` becomes
 *  `[0, " days over ", 1]`, so a card can set the numbers apart from the words. */
export function templateParts(template: string): Array<string | number> {
  const out: Array<string | number> = [];
  const re = /\{(\d+)\}/g;
  let last = 0;
  for (let m = re.exec(template); m; m = re.exec(template)) {
    if (m.index > last) out.push(template.slice(last, m.index));
    out.push(Number(m[1]));
    last = m.index + m[0].length;
  }
  if (last < template.length) out.push(template.slice(last));
  return out;
}

export interface RingWedge {
  hour: number;
  /** SVG path in a 200 × 200 box centred on 0, 0. */
  d: string;
  /** 0 to 1: the hour's time against the busiest hour's. */
  weight: number;
}

/** The day ring: one wedge per hour, midnight at the top, clockwise, each reaching out from
 *  the inner radius by its share of the busiest hour. */
export function ringWedges(hours: number[], inner = 62, depth = 34): RingWedge[] {
  const max = Math.max(1, ...hours);
  const gap = 0.012;
  const at = (r: number, a: number) => `${(r * Math.cos(a)).toFixed(2)} ${(r * Math.sin(a)).toFixed(2)}`;
  return hours.map((m, hour) => {
    const weight = m / max;
    const a0 = (hour / 24) * 2 * Math.PI - Math.PI / 2 + gap;
    const a1 = ((hour + 1) / 24) * 2 * Math.PI - Math.PI / 2 - gap;
    const outer = inner + 2 + depth * weight;
    const d =
      `M${at(inner, a0)} L${at(outer, a0)} A${outer} ${outer} 0 0 1 ${at(outer, a1)} ` +
      `L${at(inner, a1)} A${inner} ${inner} 0 0 0 ${at(inner, a0)}Z`;
    return { hour, d, weight };
  });
}

/** Rows of a share band: rows under `min` percent are folded into one `other` row, put last. */
export function foldSmall<R extends { key: string; label: string; pct: number }>(
  rows: R[],
  min: number,
  otherLabel: string,
): { key: string; label: string; pct: number }[] {
  const kept = rows.filter((r) => r.pct >= min);
  const folded = rows.filter((r) => r.pct < min);
  if (folded.length < 2) return rows.map(({ key, label, pct }) => ({ key, label, pct }));
  const pct = folded.reduce((sum, r) => sum + r.pct, 0);
  return [...kept.map(({ key, label, pct }) => ({ key, label, pct })), { key: "other", label: otherLabel, pct }];
}

/** How much of the card's text colour band segment `i` of `n` takes, in percent: the first is
 *  nearly the text, the last faint. */
export function bandShade(i: number, n: number): number {
  return n <= 1 ? 90 : Math.round(90 - (58 * i) / (n - 1));
}

/** A project's colour as the months card gives it: the top four their series colour, any other
 *  project (or none) the "other" colour. */
export function projectColour(projectId: number | undefined, top: { projectId: number }[]): string {
  const i = projectId === undefined ? -1 : top.findIndex((p) => p.projectId === projectId);
  return i >= 0 && i < 4 ? `var(--series-${i + 1})` : "var(--series-other)";
}

/** Whether a line is set vertically, as Chinese and Japanese can be: it holds a Han character. */
export function setsVertically(text: string): boolean {
  return /\p{Script=Han}/u.test(text);
}

/** How many characters the longest clause of a line has, a clause ending at punctuation or a
 *  space: a vertical motto keeps each clause in one column, so its size follows this. */
export function longestClause(text: string): number {
  return Math.max(1, ...text.split(/[\s\p{P}]+/u).map((c) => [...c].length));
}

/** How much of the accent chapter `i` of `n` mixes into the text colour, in percent: the first
 *  chapter is nearest the text, the last is the accent. */
export function chapterShade(i: number, n: number): number {
  return n <= 1 ? 100 : Math.round(35 + (65 * i) / (n - 1));
}

/** A key project's items for its portrait: the first memorable item is quoted beside the name;
 *  the rest are numbered, and each number is pinned under the month its first anchor cites. */
export function portraitParts(items: YearItem[]): {
  quote: YearItem | null;
  milestones: { item: YearItem; number: number }[];
  pins: Record<number, number[]>;
} {
  const q = items.findIndex((i) => i.level === "memorable");
  const quote = q >= 0 ? items[q] : null;
  const milestones = items.filter((_, i) => i !== q).map((item, i) => ({ item, number: i + 1 }));
  const pins: Record<number, number[]> = {};
  for (const { item, number } of milestones) {
    const first = item.anchors[0];
    if (!first) continue;
    const month = Number(first.month.slice(5, 7));
    (pins[month] ??= []).push(number);
  }
  return { quote, milestones, pins };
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
