// State of the statistics dashboard: range, ignore filter, and the latest loaded reports.
// Lantai's own state loads apart, since it collects every day's material and is slower.

import { useCallback, useRef, useState } from "react";
import { api } from "../api";
import { errorText } from "../errors";
import type { LantaiStats, StatsRangeKey, StatsReport } from "../types";

export function useStatsView() {
  const [range, setRange] = useState<StatsRangeKey>("30d");
  const [includeIgnored, setIncludeIgnored] = useState(false);
  const [data, setData] = useState<StatsReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [lantai, setLantai] = useState<LantaiStats | null>(null);
  const [lantaiLoading, setLantaiLoading] = useState(false);
  const [lantaiError, setLantaiError] = useState<string | null>(null);
  const reqRef = useRef(0);
  const coverage = useRef<AbortController | null>(null);
  const cancelLantai = useCallback(() => coverage.current?.abort(), []);

  const refreshLantai = useCallback(async (r: StatsRangeKey) => {
    coverage.current?.abort();
    const controller = new AbortController();
    coverage.current = controller;
    const { signal } = controller;
    setLantaiLoading(true);
    try {
      const res = await api.getLantaiStats(r, signal);
      if (!signal.aborted) {
        setLantai(res);
        setLantaiError(null);
      }
    } catch (e) {
      if (!signal.aborted) setLantaiError(errorText(e));
    } finally {
      if (!signal.aborted) setLantaiLoading(false);
    }
  }, []);

  const refreshActivity = useCallback(
    async (r: StatsRangeKey, inc: boolean) => {
      const req = ++reqRef.current;
      setLoading(true);
      try {
        const res = await api.getStats(r, inc);
        if (req === reqRef.current) setData(res);
      } finally {
        if (req === reqRef.current) setLoading(false);
      }
    },
    [],
  );

  const refresh = useCallback(
    (r: StatsRangeKey, inc: boolean) => {
      void refreshLantai(r);
      return refreshActivity(r, inc);
    },
    [refreshActivity, refreshLantai],
  );

  return {
    range,
    setRange,
    includeIgnored,
    setIncludeIgnored,
    data,
    loading,
    lantai,
    lantaiLoading,
    lantaiError,
    refreshActivity,
    refreshLantai,
    cancelLantai,
    refresh,
  };
}
