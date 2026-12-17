// Which sidebar rows to check for out-of-date reports, and which rows a batch plan marks stale.

import type { BatchPlan } from "../../types";

export interface StaleCandidateRow {
  key: string;
  slices: number;
  reportStatus: "draft" | "final" | null;
}

/** Periods with activity and a saved report: only those can be out of date. */
export function staleCandidates(rows: StaleCandidateRow[]): string[] {
  return rows.filter((row) => row.slices > 0 && row.reportStatus !== null).map((row) => row.key);
}

/** Reports whose inputs changed since they were written, and that can still be updated. */
export function staleKeys(plan: BatchPlan): string[] {
  return plan.items.filter((item) => item.stale && item.hasInputs).map((item) => item.periodKey);
}
