// Warnings of the latest generation of each period (date, week or month key), kept in memory
// until that period is generated again or the reader dismisses them.

import { useCallback, useState } from "react";
import type { ReportWarning } from "../types";

export function useGenerationWarnings() {
  const [byPeriod, setByPeriod] = useState<Record<string, ReportWarning[]>>({});

  /** Record a generation's warnings; an empty list clears the period. */
  const setWarnings = useCallback((key: string, warnings: ReportWarning[]) => {
    setByPeriod((prev) => {
      if (warnings.length === 0 && !(key in prev)) return prev;
      const next = { ...prev };
      if (warnings.length === 0) delete next[key];
      else next[key] = warnings;
      return next;
    });
  }, []);

  const clearWarnings = useCallback((key: string) => setWarnings(key, []), [setWarnings]);

  return { byPeriod, setWarnings, clearWarnings };
}
