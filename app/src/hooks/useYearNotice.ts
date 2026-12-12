// The December/January notice that the year in review is ready: once per year, dismissed in
// localStorage (`noticeYear` decides when it shows).

import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { noticeYear } from "../components/year/yearLayout";
import { readItem, storeItem } from "../storage";

const DISMISSED_KEY = "aj-year-notice-dismissed";

export function useYearNotice(today: string) {
  const [years, setYears] = useState<number[]>([]);
  const [dismissed, setDismissed] = useState(() => readItem(DISMISSED_KEY));
  const month = today.slice(5, 7);
  const season = month === "12" || month === "01";

  useEffect(() => {
    if (!season) return;
    api
      .listYears()
      .then((r) => setYears(r.years))
      .catch(() => {});
  }, [season]);

  const year = today ? noticeYear(today, dismissed, years) : null;
  const dismiss = useCallback(() => {
    if (year === null) return;
    storeItem(DISMISSED_KEY, String(year));
    setDismissed(String(year));
  }, [year]);

  return { year, dismiss };
}
