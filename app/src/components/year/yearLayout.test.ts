import { describe, expect, it } from "vitest";
import {
  busiestMonth,
  cardKeyStep,
  citedProjects,
  heatColumns,
  monthStarts,
  noticeYear,
  sexagenaryName,
} from "./yearLayout";

describe("heatColumns", () => {
  const cols = heatColumns(2026, [
    { date: "2026-03-02", activeMinutes: 240 },
    { date: "2026-03-03", activeMinutes: 30 },
  ], "2026-03-01");

  it("lays the year out in Monday-first weeks with padding outside the year", () => {
    // 1 January 2026 is a Thursday: the first column starts on Monday 29 December 2025.
    expect(cols[0][0]).toMatchObject({ date: "2025-12-29", outsideYear: true });
    expect(cols[0][3]).toMatchObject({ date: "2026-01-01", outsideYear: false });
    expect(cols.at(-1)!.some((c) => c.date === "2026-12-31")).toBe(true);
    expect(cols.every((c) => c.length === 7)).toBe(true);
  });

  it("marks days before the data starts and scales levels", () => {
    const all = cols.flat();
    expect(all.find((c) => c.date === "2026-02-28")!.beforeData).toBe(true);
    expect(all.find((c) => c.date === "2026-03-01")!.beforeData).toBe(false);
    expect(all.find((c) => c.date === "2026-03-02")!.level).toBe(4);
    expect(all.find((c) => c.date === "2026-03-03")!.level).toBe(1);
  });

  it("finds the column each month starts in", () => {
    const starts = monthStarts(cols);
    expect(starts).toHaveLength(12);
    expect(starts[0]).toEqual({ month: 1, column: 0 });
  });
});

describe("busiestMonth", () => {
  it("picks the most active month, the earlier on a tie, and none when empty", () => {
    const m = (month: number, activeMinutes: number) => ({
      month,
      activeMinutes,
      topMinutes: [],
      otherMinutes: 0,
    });
    expect(busiestMonth([m(1, 10), m(2, 30), m(3, 30)])?.month).toBe(2);
    expect(busiestMonth([m(1, 0)])).toBeNull();
  });
});

describe("sexagenaryName", () => {
  it("counts stems and branches from 4 CE", () => {
    // Stand-ins for the ten stems and twelve branches.
    const stems = "ABCDEFGHIJ";
    const branches = "abcdefghijkl";
    expect(sexagenaryName(2026, stems, branches)).toBe("Cg");
    expect(sexagenaryName(1984, stems, branches)).toBe("Aa");
    expect(sexagenaryName(2043, stems, branches)).toBe("Jl");
  });
});

describe("noticeYear", () => {
  const years = [2025, 2026];
  it("shows in December for this year and in January for last year", () => {
    expect(noticeYear("2026-12-01", null, years)).toBe(2026);
    expect(noticeYear("2027-01-31", null, years)).toBe(2026);
  });
  it("stays hidden outside December and January, once dismissed, or without data", () => {
    expect(noticeYear("2026-11-30", null, years)).toBeNull();
    expect(noticeYear("2026-12-12", "2026", years)).toBeNull();
    expect(noticeYear("2026-12-12", "2025", years)).toBe(2026);
    expect(noticeYear("2027-12-12", null, years)).toBeNull();
  });
});

describe("citedProjects", () => {
  const names = new Map([
    [3, "app"],
    [5, "lib"],
  ]);
  it("names each cited project once, in citation order", () => {
    const anchors = [
      { month: "2026-04", projectId: 5 },
      { month: "2026-05", projectId: 3 },
      { month: "2026-06", projectId: 5 },
    ];
    expect(citedProjects(anchors, names)).toEqual(["lib", "app"]);
  });
  it("skips projects it cannot name", () => {
    expect(citedProjects([{ month: "2026-04", projectId: 9 }], names)).toEqual([]);
  });
});

describe("cardKeyStep", () => {
  const key = (k: string, mods: Partial<Record<"metaKey" | "shiftKey", boolean>> = {}) => ({
    key: k, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...mods,
  });
  it("treats Left like Up and Right like Down", () => {
    expect(cardKeyStep(key("ArrowUp"))).toBe(-1);
    expect(cardKeyStep(key("ArrowLeft"))).toBe(-1);
    expect(cardKeyStep(key("ArrowDown"))).toBe(1);
    expect(cardKeyStep(key("ArrowRight"))).toBe(1);
  });
  it("leaves other keys and modified arrows alone", () => {
    expect(cardKeyStep(key("Enter"))).toBeNull();
    expect(cardKeyStep(key("ArrowRight", { metaKey: true }))).toBeNull();
    expect(cardKeyStep(key("ArrowDown", { shiftKey: true }))).toBeNull();
  });
});
