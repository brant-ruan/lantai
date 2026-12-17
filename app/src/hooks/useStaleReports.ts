// Out-of-date reports of one report kind. The result is kept per kind, so switching sidebar
// lists shows it at once; a new check runs only when the list on screen asks for one after its
// data changed (a scan, an assignment, a generated report). A check takes a second or more, so
// at most one runs per kind and it ends on the latest data.

import { useCallback, useRef, useState } from "react";
import { api } from "../api";
import { staleCandidates, staleKeys, type StaleCandidateRow } from "../components/sidebar/staleReports";
import type { PeriodMode } from "../types";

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
  // Signature of the result shown or being computed.
  const checked = useRef<string | null>(null);
  const running = useRef(false);

  const check = useCallback(async () => {
    if (running.current) return; // The running loop picks up the latest data.
    running.current = true;
    try {
      while (checked.current !== latest.current.signature) {
        const { candidates, signature } = latest.current;
        checked.current = signature;
        const found = candidates.length > 0
          ? staleKeys(await api.planBatch(kind, candidates, true))
          : [];
        // Newer data is checked next; showing this result first would only flicker.
        if (latest.current.signature === signature) setKeys(new Set(found));
      }
    } catch {
      // Keep the last marks (they only hint) and try again on the next request.
      checked.current = null;
    } finally {
      running.current = false;
    }
  }, [kind]);

  return { keys, signature, check };
}
