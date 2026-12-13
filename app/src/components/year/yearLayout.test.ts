import { describe, expect, it } from "vitest";
import {
  bandShade,
  busiestMonth,
  cardKeyStep,
  chapterShade,
  citedProjects,
  foldSmall,
  heatColumns,
  longestClause,
  monthStarts,
  noticeYear,
  portraitParts,
  projectColour,
  ringWedges,
  sentenceHours,
  setsVertically,
  sexagenaryName,
  templateParts,
  weightFigures,
  workingWindow,
} from "./yearLayout";
import type { YearItem, YearMonth } from "../../types";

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

describe("sexagenaryName", () => {
  it("counts stems and branches from 4 CE", () => {
    // Stand-ins for the ten stems and twelve branches.
    const stems = "ABCDEFGHIJ";
    const branches = "abcdefghijkl";
    expect(sexagenaryName(2026, stems, branches)).toBe("Cg");
    expect(sexagenaryName(1984, stems, branches)).toBe("Aa");
    expect(sexagenaryName(2043, stems, branches)).toBe("Jl");
  });
  it("has no name in a language without the cycle", () => {
    expect(sexagenaryName(2026, "", "")).toBeNull();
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

describe("weightFigures", () => {
  it("turns minutes into working days and hours per active day", () => {
    expect(weightFigures({ activeMinutes: 495 * 60, activeDays: 186 })).toEqual({ workdays: 62, perDay: 2.7 });
    expect(weightFigures({ activeMinutes: 0, activeDays: 0 })).toEqual({ workdays: 0, perDay: 0 });
  });
});

describe("workingWindow", () => {
  it("finds the nine busiest consecutive hours", () => {
    const hours = Array(24).fill(0);
    for (let h = 10; h < 19; h++) hours[h] = 10;
    hours[2] = 10;
    expect(workingWindow(hours)).toEqual({ start: 10, end: 19, pct: 90 });
  });
  it("wraps past midnight and is null without time", () => {
    const hours = Array(24).fill(0);
    hours[22] = hours[23] = hours[0] = hours[1] = 5;
    expect(workingWindow(hours, 4)).toEqual({ start: 22, end: 2, pct: 100 });
    expect(workingWindow(Array(24).fill(0))).toBeNull();
  });
});

describe("templateParts", () => {
  it("splits text from placeholders", () => {
    expect(templateParts("{0} days over {1}")).toEqual([0, " days over ", 1]);
    expect(templateParts("平均每天 {0} 小时")).toEqual(["平均每天 ", 0, " 小时"]);
    expect(templateParts("no numbers")).toEqual(["no numbers"]);
  });
});

describe("ringWedges", () => {
  it("gives one wedge per hour weighted by the busiest hour", () => {
    const hours = Array(24).fill(0);
    hours[15] = 30;
    hours[9] = 15;
    const w = ringWedges(hours);
    expect(w).toHaveLength(24);
    expect(w[15].weight).toBe(1);
    expect(w[9].weight).toBe(0.5);
    expect(w[0].weight).toBe(0);
    expect(w[0].d.startsWith("M")).toBe(true);
  });
});

describe("busiestMonth", () => {
  const m = (month: number, activeMinutes: number) =>
    ({ month, activeMinutes, topMinutes: [], otherMinutes: 0 }) as YearMonth;
  it("takes the month with the most time, the earlier on a tie", () => {
    expect(busiestMonth([m(1, 10), m(2, 30), m(3, 30)])?.month).toBe(2);
    expect(busiestMonth([m(1, 0)])).toBeNull();
  });
});

describe("sentenceHours", () => {
  it("rounds to whole hours from ten up", () => {
    expect(sentenceHours(725)).toBe("12");
    expect(sentenceHours(150)).toBe("2.5");
    expect(sentenceHours(0)).toBe("0.0");
  });
});

describe("chapterShade", () => {
  it("runs from near the text to the accent", () => {
    expect([0, 1, 2].map((i) => chapterShade(i, 3))).toEqual([35, 68, 100]);
    expect(chapterShade(0, 1)).toBe(100);
  });
});

describe("portraitParts", () => {
  const item = (level: YearItem["level"], text: string, months: string[]): YearItem => ({
    level,
    text,
    when: "",
    anchors: months.map((month) => ({ month, projectId: 3 })),
  });
  it("quotes the first memorable item and pins the rest under their months", () => {
    const parts = portraitParts([
      item("milestone", "a", ["2026-02", "2026-03"]),
      item("memorable", "b", ["2026-04"]),
      item("memorable", "c", ["2026-02"]),
      item("milestone", "d", []),
    ]);
    expect(parts.quote?.text).toBe("b");
    expect(parts.milestones.map((m) => [m.item.text, m.number])).toEqual([
      ["a", 1],
      ["c", 2],
      ["d", 3],
    ]);
    expect(parts.pins).toEqual({ 2: [1, 2] });
  });
  it("has no quote without a memorable item", () => {
    expect(portraitParts([item("milestone", "a", ["2026-01"])]).quote).toBeNull();
  });
});

describe("foldSmall", () => {
  const rows = [
    { key: "a", label: "A", pct: 70 },
    { key: "b", label: "B", pct: 22 },
    { key: "c", label: "C", pct: 5 },
    { key: "d", label: "D", pct: 3 },
  ];
  it("folds two or more small rows into one, last", () => {
    expect(foldSmall(rows, 6, "Others").map((r) => [r.key, r.pct])).toEqual([
      ["a", 70],
      ["b", 22],
      ["other", 8],
    ]);
  });
  it("keeps a single small row as it is", () => {
    expect(foldSmall(rows, 4, "Others").map((r) => r.key)).toEqual(["a", "b", "c", "d"]);
  });
});

describe("bandShade", () => {
  it("fades from near the text", () => {
    expect([0, 1, 2].map((i) => bandShade(i, 3))).toEqual([90, 61, 32]);
    expect(bandShade(0, 1)).toBe(90);
  });
});

describe("projectColour", () => {
  const top = [{ projectId: 4 }, { projectId: 9 }];
  it("gives the top projects their series and the rest the other colour", () => {
    expect(projectColour(9, top)).toBe("var(--series-2)");
    expect(projectColour(5, top)).toBe("var(--series-other)");
    expect(projectColour(undefined, top)).toBe("var(--series-other)");
  });
});

describe("setsVertically", () => {
  it("is true for a line with Han characters only", () => {
    expect(setsVertically("把方法沉淀为工具")).toBe(true);
    expect(setsVertically("Carry the method forward")).toBe(false);
  });
});

describe("longestClause", () => {
  it("counts the longest run between punctuation", () => {
    expect(longestClause("把设计磨成系统，把工作收成成品。")).toBe(7);
    expect(longestClause("")).toBe(1);
  });
});
