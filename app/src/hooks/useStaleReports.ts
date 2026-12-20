// Out-of-date reports of one report kind. The result is kept per kind, so switching sidebar
// lists shows it at once; a new check runs only when the list on screen asks for one after its
// data changed (a scan, an assignment, a generated report). A check takes a second or more, so
// at most one runs per kind and it ends on the latest data.

import { useMemo, useRef, useState } from "react";
import { api } from "../api";
import {
  staleCandidates,
  staleChecker,
  staleKeys,
  type StaleCandidateRow,
} from "../components/sidebar/staleReports";
import type { PeriodMode } from "../types";

// Both the sidebar marks and the batch picker include final reports.
export async function findStale(kind: PeriodMode, candidates: string[]) {
  return staleKeys(await api.planBatch(kind, candidates, true));
}

export interface StaleReports {
  keys: ReadonlySet<string>;
  /** Changes whenever the result may be outdated; the visible list checks again then. */
  signature: string;
  check: () => Promise<void>;
}

export function useStaleReports(
  kind: PeriodMode,
  rows: StaleCandidateRow[],
  revision: number,
): StaleReports {
  const candidates = staleCandidates(rows);
  const signature = JSON.stringify([revision, candidates]);
  const [keys, setKeys] = useState<ReadonlySet<string>>(() => new Set());
  const latest = useRef({ candidates, signature });
  latest.current = { candidates, signature };
  const check = useMemo(
    () => staleChecker(() => latest.current, (keys) => findStale(kind, keys), setKeys),
    [kind],
  );

  return { keys, signature, check };
}
