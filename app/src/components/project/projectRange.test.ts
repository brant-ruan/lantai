import { describe, expect, it } from "vitest";
import { DEFAULT_RANGE, RANGE_OPTIONS, projectRangeParams, rangeStart } from "./projectRange";

describe("rangeStart", () => {
  it("counts days back from today, today included", () => {
    expect(rangeStart("2026-12-06", "7d")).toBe("2026-11-30");
    expect(rangeStart("2026-12-06", "30d")).toBe("2026-11-07");
  });

  it("counts whole ISO weeks, starting on a Monday", () => {
    // 2026-12-06 is a Sunday in the week starting Monday 2026-11-30.
    expect(rangeStart("2026-12-06", "4w")).toBe("2026-11-09");
    expect(rangeStart("2026-11-30", "4w")).toBe("2026-11-09");
    expect(rangeStart("2026-12-06", "12w")).toBe("2026-09-14");
  });

  it("starts on the first calendar day even when a week spans two years", () => {
    expect(rangeStart("2026-12-06", "3m")).toBe("2026-10-01");
    expect(rangeStart("2027-01-01", "3m")).toBe("2026-11-01");
    expect(rangeStart("2026-12-06", "12m")).toBe("2026-01-01");
    expect(rangeStart("2026-12-06", "4q")).toBe("2026-01-01");
    expect(rangeStart("2027-01-01", "4q")).toBe("2026-04-01");
    expect(rangeStart("2026-12-06", "8q")).toBe("2025-01-01");
  });

  it("has no start for all time or an unknown today", () => {
    expect(rangeStart("2026-12-06", "all")).toBeNull();
    expect(rangeStart("", "30d")).toBeNull();
  });
});

describe("projectRangeParams", () => {
  it("names the range and granularity in the period key", () => {
    expect(projectRangeParams("2026-12-06", "8w", "weekly")).toEqual({
      sinceDate: "2026-10-12",
      untilDate: null,
      periodKey: "last-8w-weekly",
    });
    expect(projectRangeParams("2026-12-06", "all", "monthly").periodKey).toBe("all-monthly");
    expect(projectRangeParams("2026-12-06", "30d", "daily").periodKey).toBe("last-30d");
  });

  it("offers each granularity its own unit, defaults included", () => {
    for (const g of ["daily", "weekly", "monthly", "quarterly"] as const) {
      expect(RANGE_OPTIONS[g]).toContain(DEFAULT_RANGE[g]);
    }
    expect(RANGE_OPTIONS.weekly.every((r) => r === "all" || r.endsWith("w"))).toBe(true);
    expect(RANGE_OPTIONS.monthly.every((r) => r === "all" || r.endsWith("m"))).toBe(true);
    expect(RANGE_OPTIONS.quarterly.every((r) => r === "all" || r.endsWith("q"))).toBe(true);
    expect(projectRangeParams("2026-12-06", "4q", "quarterly").periodKey).toBe("last-4q-quarterly");
  });
});
