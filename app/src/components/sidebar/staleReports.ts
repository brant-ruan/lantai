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

interface Check {
  candidates: string[];
  signature: string;
}

/** Coalesce background checks. A failed check must not swallow a newer request. */
export function staleChecker(
  latest: () => Check,
  find: (candidates: string[]) => Promise<string[]>,
  publish: (keys: ReadonlySet<string>) => void,
) {
  let checked: string | null = null;
  let running = false;
  return async () => {
    if (running) return;
    running = true;
    try {
      while (checked !== latest().signature) {
        const { candidates, signature } = latest();
        let found: string[];
        try {
          found = candidates.length ? await find(candidates) : [];
        } catch {
          // Keep the last marks. Retry the same revision only on a new request.
          if (signature === latest().signature) return;
          continue;
        }
        if (signature !== latest().signature) continue;
        checked = signature;
        publish(new Set(found));
      }
    } finally {
      running = false;
    }
  };
}
