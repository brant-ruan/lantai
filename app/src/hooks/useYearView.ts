// State of the year in review: the years offered, the selected year and its numbers. The page
// loads when shown; the selected year is kept while the app runs.

import { useCallback, useRef, useState } from "react";
import { api } from "../api";
import type { YearStats, YearsResponse } from "../types";

export function useYearView() {
  const [years, setYears] = useState<YearsResponse | null>(null);
  const [year, setYear] = useState<number | null>(null);
  const yearRef = useRef<number | null>(null);
  const [data, setData] = useState<YearStats | null>(null);
  const [loading, setLoading] = useState(false);
  const reqRef = useRef(0);

  /** Load the years and the numbers of `wanted`, else the selected year, else the default. */
  const refresh = useCallback(async (wanted?: number) => {
    const req = ++reqRef.current;
    // Set at once: opening the page also refreshes, and that call must keep this year.
    if (wanted !== undefined) yearRef.current = wanted;
    setLoading(true);
    try {
      const offered = await api.listYears();
      if (req !== reqRef.current) return;
      const target = yearRef.current ?? offered.defaultYear;
      yearRef.current = target;
      setYears(offered);
      setYear(target);
      const stats = await api.getYearStats(target);
      if (req === reqRef.current) setData(stats);
    } finally {
      if (req === reqRef.current) setLoading(false);
    }
  }, []);

  return { years, year, data, loading, refresh };
}
