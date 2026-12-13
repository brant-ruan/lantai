// State of the year in review: the years offered, the selected year, its numbers and its
// narrative, generating the narrative (a report job keyed by the year, with progress events)
// and its version history. The page loads when shown; the selected year is kept while the app runs.

import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { errorText } from "../errors";
import { useT } from "../i18n";
import type { ReportVersion, YearNarrativeState, YearStats, YearsResponse } from "../types";
import { advanceSteps, type Steps } from "../components/year/yearProgress";

/** A generation or motto request in flight for a year, with its latest step. */
export interface YearJob {
  year: number;
  progress: string;
  /** Steps finished and in all, once a count has arrived (not for a motto). */
  steps: Steps | null;
}

const YEAR_KEY = /^\d{4}$/;

export function useYearView() {
  const progressText = useT().progress;
  const [years, setYears] = useState<YearsResponse | null>(null);
  const [year, setYear] = useState<number | null>(null);
  const yearRef = useRef<number | null>(null);
  const [data, setData] = useState<YearStats | null>(null);
  const [narrative, setNarrative] = useState<YearNarrativeState | null>(null);
  const [loading, setLoading] = useState(false);
  const [job, setJob] = useState<YearJob | null>(null);
  const [error, setError] = useState<string | null>(null);
  // The year's versions while its history is open, else null.
  const [versions, setVersions] = useState<ReportVersion[] | null>(null);
  const reqRef = useRef(0);
  const historyReq = useRef(0);
  const [loadError, setLoadError] = useState<string | null>(null);

  const closeHistory = useCallback(() => {
    historyReq.current++;
    setVersions(null);
  }, []);

  /** Load the years and the numbers of `wanted`, else the selected year, else the default. */
  const refresh = useCallback(async (wanted?: number) => {
    const req = ++reqRef.current;
    // Set at once: opening the page also refreshes, and that call must keep this year.
    if (wanted !== undefined && wanted !== yearRef.current) {
      yearRef.current = wanted;
      setYear(wanted);
      setData(null);
      setNarrative(null);
      closeHistory();
      setError(null);
    }
    setLoadError(null);
    setLoading(true);
    try {
      const offered = await api.listYears();
      if (req !== reqRef.current) return;
      const target = yearRef.current ?? offered.defaultYear;
      yearRef.current = target;
      setYears(offered);
      setYear(target);
      const [stats, story] = await Promise.all([
        api.getYearStats(target),
        api.getYearNarrative(target).catch((e) => {
          if (req === reqRef.current) setLoadError(errorText(e));
          return null;
        }),
      ]);
      if (req === reqRef.current) {
        setData(stats);
        setNarrative(story);
      }
    } catch (e) {
      if (req === reqRef.current) setLoadError(errorText(e));
    } finally {
      if (req === reqRef.current) setLoading(false);
    }
  }, [closeHistory]);

  // A job started elsewhere (or before a reload) still shows; its steps arrive as events.
  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    let disposed = false;
    const keep = (p: Promise<() => void>) =>
      void p.then((fn) => (disposed ? fn() : unlisteners.push(fn)));
    keep(
      api.onReportProgress(({ key, progress }) => {
        if (!YEAR_KEY.test(key)) return;
        setJob((j) => ({
          year: Number(key),
          progress: progressText(progress),
          steps: advanceSteps(j?.year === Number(key) ? j.steps : null, progress),
        }));
      }),
    );
    keep(
      api.onReportJobFinished((key) => {
        if (!YEAR_KEY.test(key)) return;
        setJob(null);
        void refresh();
      }),
    );
    void api.runningReportJobs().then((keys) => {
      const running = keys.find((k) => YEAR_KEY.test(k));
      if (running && !disposed) setJob((j) => j ?? { year: Number(running), progress: "", steps: null });
    });
    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [progressText, refresh]);

  const run = useCallback(
    async (target: number, work: () => Promise<unknown>) => {
      setError(null);
      closeHistory();
      setJob({ year: target, progress: "", steps: null });
      try {
        await work();
      } catch (e) {
        const text = errorText(e);
        if (target === yearRef.current && !text.includes("cancelled")) setError(text);
      } finally {
        setJob(null);
        void refresh();
      }
    },
    [closeHistory, refresh],
  );

  /** Generate the selected year's narrative; `update` reviews only changed projects again. */
  const generate = useCallback(
    (update: boolean) => {
      const target = yearRef.current;
      if (target !== null) void run(target, () => api.generateYearNarrative(target, update));
    },
    [run],
  );

  const anotherMotto = useCallback(() => {
    const target = yearRef.current;
    if (target !== null) void run(target, () => api.anotherYearMotto(target));
  }, [run]);

  /** Open the selected year's version history. */
  const openHistory = useCallback(async () => {
    const target = yearRef.current;
    if (target === null) return;
    const req = ++historyReq.current;
    try {
      const rows = await api.getYearVersions(target);
      if (req === historyReq.current) setVersions(rows);
    } catch (e) {
      if (req === historyReq.current) setError(errorText(e));
    }
  }, []);

  /** Make an older version the current one: the cards then show it. */
  const restoreVersion = useCallback(
    async (versionId: number) => {
      const target = yearRef.current;
      if (target === null) return;
      const req = ++historyReq.current;
      try {
        await api.restoreReportVersion({
          reportType: "yearly",
          periodKey: String(target),
          projectId: null,
          versionId,
        });
        // A closed history stays closed, but the visible cards still need the restored text.
        if (target === yearRef.current) void refresh();
        if (req === historyReq.current) await openHistory();
      } catch (e) {
        if (target === yearRef.current) setError(errorText(e));
      }
    },
    [openHistory, refresh],
  );

  const stop = useCallback(() => {
    if (job) void api.cancelReportGeneration(String(job.year));
  }, [job]);

  return {
    years,
    year,
    data,
    narrative,
    loading,
    job,
    error: error ?? loadError,
    versions,
    refresh,
    generate,
    anotherMotto,
    openHistory,
    closeHistory,
    restoreVersion,
    stop,
  };
}
