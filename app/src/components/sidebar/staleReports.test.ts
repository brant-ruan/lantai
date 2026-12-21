// Candidate selection, background checks and recovery from transient failures.
import { describe, expect, it, vi } from "vitest";
import type { BatchItem, BatchPlan } from "../../types";
import { staleCandidates, staleChecker, staleKeys } from "./staleReports";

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

  it("checks newer data after a failure without starting parallel checks", async () => {
    let pending = { candidates: ["a"], signature: "1" };
    const find = vi.fn().mockRejectedValueOnce(new Error("busy")).mockResolvedValue(["b"]);
    const publish = vi.fn();
    const check = staleChecker(() => pending, find, publish);
    const old = check();
    pending = { candidates: ["b"], signature: "2" };
    const next = check();
    expect(find).toHaveBeenCalledTimes(1);
    await Promise.all([old, next]);
    await check();
    expect(find.mock.calls.map(([keys]) => keys)).toEqual([["a"], ["b"]]);
    expect(publish.mock.calls).toEqual([[new Set(["b"])]]);
  });

  it("keeps marks on failure and retries on the next request", async () => {
    const find = vi.fn().mockRejectedValueOnce(new Error("busy")).mockResolvedValue([]);
    const publish = vi.fn();
    const check = staleChecker(() => ({ candidates: ["a"], signature: "1" }), find, publish);
    await check();
    expect(publish).not.toHaveBeenCalled();
    await check();
    expect(publish).toHaveBeenCalledWith(new Set());
  });
});

it("discards a late result after leaving the list and checks again on return", async () => {
  const signal = new AbortController();
  const publish = vi.fn();
  const check = staleChecker(() => ({ candidates: ["x"], signature: "1" }), async () => ["x"], publish);
  const old = check(signal.signal);
  signal.abort();
  await check();
  await old;
  expect(publish).toHaveBeenCalledTimes(1);
});
