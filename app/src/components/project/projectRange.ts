// Time ranges of the project page, counted in the unit of the roll-up granularity: days for
// daily, ISO weeks for weekly, months (of weeks, as monthly reports group them) for monthly.
// Pure: turns a range into the dates and key the project workbench and roll-up are loaded with.

import { isoWeekKey, shiftMonth, weekMonth } from "../sidebar/dates";
import type { ProjectRangeKey, RollupGranularity } from "../../types";

export const RANGE_OPTIONS: Record<RollupGranularity, readonly ProjectRangeKey[]> = {
  daily: ["7d", "14d", "30d", "all"],
  weekly: ["4w", "8w", "12w", "all"],
  monthly: ["3m", "6m", "12m", "all"],
};

export const DEFAULT_RANGE: Record<RollupGranularity, ProjectRangeKey> = {
  daily: "30d",
  weekly: "8w",
  monthly: "6m",
};

export type RangeUnit = "d" | "w" | "m";

/** How many periods a range covers and in which unit; null for all time. */
export function rangeSpan(range: ProjectRangeKey): { count: number; unit: RangeUnit } | null {
  const m = /^(\d+)([dwm])$/.exec(range);
  return m ? { count: Number(m[1]), unit: m[2] as RangeUnit } : null;
}

const pad2 = (n: number) => String(n).padStart(2, "0");

function shiftDate(ymd: string, deltaDays: number): string {
  const [y, m, d] = ymd.split("-").map(Number);
  const dt = new Date(y, m - 1, d + deltaDays);
  return `${dt.getFullYear()}-${pad2(dt.getMonth() + 1)}-${pad2(dt.getDate())}`;
}

function mondayOf(ymd: string): string {
  const [y, m, d] = ymd.split("-").map(Number);
  return shiftDate(ymd, -((new Date(y, m - 1, d).getDay() + 6) % 7));
}

/** The Monday of the first week whose Thursday falls in `ym`. */
function firstMondayOfMonth(ym: string): string {
  const [y, m] = ym.split("-").map(Number);
  const first = `${ym}-01`;
  const toThursday = (4 - new Date(y, m - 1, 1).getDay() + 7) % 7;
  return shiftDate(first, toThursday - 3);
}

/** First local date inside `range` ending with the period containing `today`. */
export function rangeStart(today: string, range: ProjectRangeKey): string | null {
  const span = rangeSpan(range);
  if (!span || !today) return null;
  const back = span.count - 1;
  switch (span.unit) {
    case "d":
      return shiftDate(today, -back);
    case "w":
      return shiftDate(mondayOf(today), -7 * back);
    case "m": {
      const month = weekMonth(isoWeekKey(today));
      return month ? firstMondayOfMonth(shiftMonth(month, -back)) : null;
    }
  }
}

export function projectRangeParams(
  today: string,
  range: ProjectRangeKey,
  granularity: RollupGranularity,
) {
  // The period key also names the export file, so it says how entries are grouped.
  const suffix = granularity === "weekly" ? "-weekly" : granularity === "monthly" ? "-monthly" : "";
  const sinceDate = rangeStart(today, range);
  return {
    sinceDate,
    untilDate: null,
    periodKey: sinceDate === null ? `all${suffix}` : `last-${range}${suffix}`,
  };
}
