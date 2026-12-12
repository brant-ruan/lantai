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

  it("counts months of weeks, starting on the month's first Monday", () => {
    // December 2026 starts with the week of Monday 2026-11-30 (its Thursday is 12-03).
    expect(rangeStart("2026-12-06", "3m")).toBe("2026-09-28");
    // 2027-01-01 (a Friday) still belongs to December's last week, so it counts as December.
    expect(rangeStart("2027-01-01", "3m")).toBe("2026-09-28");
    expect(rangeStart("2027-01-04", "3m")).toBe("2026-11-02");
    expect(rangeStart("2026-12-06", "12m")).toBe("2025-12-29");
  });

  it("counts quarters of months, starting on the quarter's first Monday", () => {
    // 2026-Q4 starts with October's first week (Monday 2026-09-28, Thursday 10-01).
    expect(rangeStart("2026-12-06", "4q")).toBe("2025-12-29");
    expect(rangeStart("2026-10-01", "4q")).toBe("2025-12-29");
    // 2027-01-01 still belongs to December's last week, so it counts as 2026-Q4.
    expect(rangeStart("2027-01-01", "4q")).toBe("2025-12-29");
    expect(rangeStart("2027-01-04", "4q")).toBe("2026-03-30");
    expect(rangeStart("2026-12-06", "8q")).toBe("2024-12-30");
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
