// Time ranges of the project page, counted in the unit of the roll-up granularity: days for
// daily, ISO weeks for weekly, calendar months and quarters for longer ranges.
// Pure: turns a range into the dates and key the project workbench and roll-up are loaded with.

import { mondayOf, shiftDate, shiftMonth } from "../../dates";
import type { ProjectRangeKey, RollupGranularity } from "../../types";

export const RANGE_OPTIONS: Record<RollupGranularity, readonly ProjectRangeKey[]> = {
  daily: ["7d", "14d", "30d", "all"],
  weekly: ["4w", "8w", "12w", "all"],
  monthly: ["3m", "6m", "12m", "all"],
  quarterly: ["4q", "8q", "all"],
};

export const DEFAULT_RANGE: Record<RollupGranularity, ProjectRangeKey> = {
  daily: "30d",
  weekly: "8w",
  monthly: "6m",
  quarterly: "4q",
};

export type RangeUnit = "d" | "w" | "m" | "q";

/** How many periods a range covers and in which unit; null for all time. */
export function rangeSpan(range: ProjectRangeKey): { count: number; unit: RangeUnit } | null {
  const m = /^(\d+)([dwmq])$/.exec(range);
  return m ? { count: Number(m[1]), unit: m[2] as RangeUnit } : null;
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
      return `${shiftMonth(today.slice(0, 7), -back)}-01`;
    }
    case "q": {
      const month = today.slice(0, 7);
      // The first month of the current quarter, then whole quarters back.
      const intoQuarter = (Number(month.slice(5)) - 1) % 3;
      return `${shiftMonth(month, -intoQuarter - 3 * back)}-01`;
    }
  }
}

export function projectRangeParams(
  today: string,
  range: ProjectRangeKey,
  granularity: RollupGranularity,
) {
  // The period key also names the export file, so it says how entries are grouped.
  const suffix = granularity === "daily" ? "" : `-${granularity}`;
  const sinceDate = rangeStart(today, range);
  return {
    sinceDate,
    untilDate: null,
    periodKey: sinceDate === null ? `all${suffix}` : `last-${range}${suffix}`,
  };
}
