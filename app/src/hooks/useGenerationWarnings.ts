// Warnings of the latest generation of each period (date, week or month key), with the version
// that generation wrote, kept in memory until that period is generated again or the reader
// dismisses them. They describe that version only, so the report shows them while it is current.

import { useCallback, useState } from "react";
import type { ReportWarning } from "../types";

export interface GenerationWarnings {
  /** The version the generation wrote; `null` when it wrote none. */
  versionId: number | null;
  warnings: ReportWarning[];
}

export function useGenerationWarnings() {
  const [byPeriod, setByPeriod] = useState<Record<string, GenerationWarnings>>({});

  /** Record a generation's warnings; an empty list clears the period. */
  const setWarnings = useCallback(
    (key: string, warnings: ReportWarning[], versionId: number | null = null) => {
      setByPeriod((prev) => {
        if (warnings.length === 0 && !(key in prev)) return prev;
        const next = { ...prev };
        if (warnings.length === 0) delete next[key];
        else next[key] = { versionId, warnings };
        return next;
      });
    },
    [],
  );

  const clearWarnings = useCallback((key: string) => setWarnings(key, []), [setWarnings]);

  return { byPeriod, setWarnings, clearWarnings };
}
