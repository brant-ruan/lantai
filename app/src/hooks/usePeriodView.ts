// Day, week, month and quarter views each own their selection, prompt and active pane.
// Their loaders supply a matching workbench and report.

import { useCallback, useRef, useState, type MutableRefObject } from "react";
import type { ReportState, DayWorkbench } from "../types";
import { useViewData } from "./useViewData";

export interface PeriodLoaders {
  workbench: (period: string) => Promise<DayWorkbench>;
  reportState: (period: string, engine: string | null) => Promise<ReportState>;
}

export type PeriodPane = "report" | "sessions";

export function usePeriodView(
  loaders: PeriodLoaders,
  engineRef: MutableRefObject<string>,
  setSelectedEngine: (engine: string) => void,
) {
  const [selected, setSelected] = useState("");
  const { data, load } = useViewData<{ workbench: DayWorkbench; reportState: ReportState }>(selected);
  const [prompt, setPrompt] = useState("");
  const [pane, setPane] = useState<PeriodPane>("report");
  const selectedRef = useRef(selected);
  selectedRef.current = selected;

  // Stable: reads the engine through a ref so changing it does not refetch twice.
  const refresh = useCallback(
    (period: string, engineOverride?: string) =>
      load(period, async (current) => {
        if (!period) return null;
        const workbench = await loaders.workbench(period);
        if (!current()) return null;
        const engine = engineOverride ?? (engineRef.current || workbench.defaultEngine);
        const reportState = await loaders.reportState(period, engine || null);
        if (!current()) return null;
        if (!engineRef.current && workbench.defaultEngine) {
          setSelectedEngine(workbench.defaultEngine);
        }
        const { prompts } = workbench;
        const fallback = prompts.find((p) => p.isDefault)?.name ?? prompts[0]?.name ?? "";
        setPrompt((prev) => (prompts.some((p) => p.name === prev) ? prev : fallback));
        return { workbench, reportState };
      }),
    [load, loaders, engineRef, setSelectedEngine],
  );

  return {
    selected,
    setSelected,
    selectedRef,
    workbench: data?.workbench ?? null,
    reportState: data?.reportState ?? null,
    prompt,
    setPrompt,
    pane,
    setPane,
    refresh,
  };
}

export type PeriodView = ReturnType<typeof usePeriodView>;
