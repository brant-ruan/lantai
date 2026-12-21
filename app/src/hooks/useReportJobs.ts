// Report generation jobs in flight, keyed by period (date, week or month) with their stage.
// Tracks backend events so the state survives switching views and webview reloads.

import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type { GenStage, ReportProgress } from "../types";

function stageOf(p: ReportProgress): GenStage {
  return p.stage === "digestsPending" || p.stage === "sliceDigested" ? "stage1" : "stage2";
}

/** Consecutive progress events often belong to the same visible stage. */
export function withJobStage(
  jobs: Record<string, GenStage>,
  key: string,
  stage: GenStage,
  keepStage = false,
): Record<string, GenStage> {
  if (jobs[key] === stage || (keepStage && jobs[key] !== undefined)) return jobs;
  return { ...jobs, [key]: stage };
}

export function useReportJobs() {
  const [jobs, setJobs] = useState<Record<string, GenStage>>({});

  /** Mark a job as running; `keepStage` leaves a stage reported earlier untouched. */
  const startJob = useCallback((key: string, stage: GenStage, keepStage = false) => {
    setJobs((prev) => withJobStage(prev, key, stage, keepStage));
  }, []);

  const finishJob = useCallback((key: string) => {
    setJobs((prev) => {
      if (!(key in prev)) return prev;
      const next = { ...prev };
      delete next[key];
      return next;
    });
  }, []);

  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    let disposed = false;
    const keep = (p: Promise<() => void>) =>
      void p.then((fn) => (disposed ? fn() : unlisteners.push(fn)));
    keep(
      api.onReportProgress(({ key, progress }) => {
        console.debug(`[report ${key}]`, progress);
        startJob(key, stageOf(progress));
      }),
    );
    keep(api.onReportJobFinished(finishJob));
    void api.runningReportJobs().then((keys) =>
      setJobs((prev) => {
        if (keys.every((k) => prev[k] !== undefined)) return prev;
        const next = { ...prev };
        for (const k of keys) next[k] ??= "stage1";
        return next;
      }),
    );
    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [finishJob, startJob]);

  return { jobs, anyRunning: Object.keys(jobs).length > 0, startJob, finishJob };
}
