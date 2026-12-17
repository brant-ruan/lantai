import { describe, expect, it } from "vitest";
import type { BatchItem, BatchPlan } from "../../types";
import { staleCandidates, staleKeys } from "./staleReports";

const item = (periodKey: string, stale: boolean, hasInputs: boolean): BatchItem => ({
  periodKey, stale, hasInputs, missingParts: [], status: "draft", action: "skip", canRegenerate: true,
});

describe("stale reports", () => {
  it("checks only active periods that have a report", () => {
    expect(staleCandidates([
      { key: "a", slices: 2, reportStatus: "draft" },
      { key: "b", slices: 0, reportStatus: "final" },
      { key: "c", slices: 3, reportStatus: null },
      { key: "d", slices: 1, reportStatus: "final" },
    ])).toEqual(["a", "d"]);
  });

  it("marks stale reports that still have inputs", () => {
    const plan: BatchPlan = {
      items: [item("a", true, true), item("b", false, true), item("c", true, false)],
      missingCount: 0, staleCount: 1, regenerateCount: 2, batchConcurrency: 1,
    };
    expect(staleKeys(plan)).toEqual(["a"]);
  });
});
