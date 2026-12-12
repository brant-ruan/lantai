import { describe, expect, it } from "vitest";
import { summarizeWarnings } from "./generationWarnings";

describe("summarizeWarnings", () => {
  it("shows nothing when only harmless warnings came back", () => {
    expect(summarizeWarnings([])).toBeNull();
    expect(
      summarizeWarnings([
        { kind: "noPreviousVersion" },
        { kind: "weeksWithoutReport", weeks: ["2026-W47"] },
        { kind: "monthsWithoutReport", months: ["2026-11"] },
      ]),
    ).toBeNull();
  });

  it("groups failed digests and unclustered projects without repeats", () => {
    const s = summarizeWarnings([
      { kind: "digestFailed", sliceId: 97, error: "bad JSON" },
      { kind: "digestFailed", sliceId: 12, error: "timeout" },
      { kind: "digestFailed", sliceId: 97, error: "bad JSON again" },
      { kind: "clusteringFailed", project: "app", error: "no clusters" },
      { kind: "dayClusteringFailed", project: "app", error: "no clusters" },
      { kind: "structureRepaired", errors: ["line 3: unknown section", "missing \"## web\""] },
    ]);
    expect(s).toEqual({
      failedSlices: [97, 12],
      unclusteredProjects: ["app"],
      structureRepaired: true,
      details: [
        "S97: bad JSON",
        "S12: timeout",
        "S97: bad JSON again",
        "app: no clusters",
        "app: no clusters",
        "line 3: unknown section",
        "missing \"## web\"",
      ],
    });
  });
});
