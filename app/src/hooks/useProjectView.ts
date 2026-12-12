// State of the project view: the selected project, its rollup granularity and a time range
// per granularity (each counted in its own unit), and the loaded workbench and rollup.

import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type {
  ProjectRangeKey,
  ProjectRollup,
  ProjectWorkbench,
  RollupGranularity,
} from "../types";
import { readChoice, storeItem } from "../storage";
import { DEFAULT_RANGE, projectRangeParams } from "../components/project/projectRange";

export type ProjectPane = "rollup" | "timeline";
/** A management card open above the project's sessions. */
export type ProjectManage = "details" | "rules" | null;

export function useProjectView(today: string) {
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [granularity, setGranularity] = useState<RollupGranularity>(() =>
    readChoice("aj-rollup-granularity", ["daily", "weekly", "monthly", "quarterly"], "daily"),
  );
  useEffect(() => storeItem("aj-rollup-granularity", granularity), [granularity]);
  const [ranges, setRanges] = useState(DEFAULT_RANGE);
  const range = ranges[granularity];
  const setRange = useCallback(
    (next: ProjectRangeKey) => setRanges((prev) => ({ ...prev, [granularity]: next })),
    [granularity],
  );
  const [workbench, setWorkbench] = useState<ProjectWorkbench | null>(null);
  const [rollup, setRollup] = useState<ProjectRollup | null>(null);
  const [pane, setPane] = useState<ProjectPane>("rollup");
  const [manage, setManage] = useState<ProjectManage>(null);
  /** Open a management card; it lives on the sessions tab. */
  const openManage = useCallback((m: ProjectManage) => {
    setManage(m);
    if (m) setPane("timeline");
  }, []);

  const params = useMemo(
    () => projectRangeParams(today, range, granularity),
    [today, range, granularity],
  );

  const refresh = useCallback(
    async (projectId: number) => {
      const [pwb, r] = await Promise.all([
        api.projectWorkbench(projectId, params.sinceDate, params.untilDate),
        api.getProjectRollup({
          projectId,
          periodKey: params.periodKey,
          granularity,
          sinceDate: params.sinceDate,
          untilDate: params.untilDate,
        }),
      ]);
      setWorkbench(pwb);
      setRollup(r);
    },
    [params, granularity],
  );

  const clear = useCallback(() => {
    setSelectedId(null);
    setManage(null);
    setWorkbench(null);
    setRollup(null);
  }, []);

  return {
    selectedId,
    setSelectedId,
    range,
    setRange,
    granularity,
    setGranularity,
    workbench,
    rollup,
    pane,
    setPane,
    manage,
    openManage,
    refresh,
    clear,
  };
}
