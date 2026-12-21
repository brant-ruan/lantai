// What every view shares: the day, week, month and quarter lists, prompts and projects,
// loaded together. A refresh also keeps each view's selection valid (picking a first one on
// start, dropping a project that no longer exists).

import { useCallback, useMemo, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { api } from "../api";
import { errorText } from "../errors";
import { readItem, storeItem } from "../storage";
import type {
  DayOverview,
  Diagnostics,
  MonthOverview,
  PeriodMode,
  ProjectsOverview,
  PromptItem,
  QuarterOverview,
  WeekOverview,
} from "../types";

/** The views' selection setters, which a refresh corrects. */
export interface MetadataSelections {
  setSelectedDate: Dispatch<SetStateAction<string>>;
  setSelectedWeek: Dispatch<SetStateAction<string>>;
  setSelectedMonth: Dispatch<SetStateAction<string>>;
  setSelectedQuarter: Dispatch<SetStateAction<string>>;
  setSelectedProjectId: Dispatch<SetStateAction<number | null>>;
}

const SHOW_IGNORED_DAYS_KEY = "aj-show-ignored-days";

/**
 * `selections` is a ref because the view hooks that own the setters are created after this
 * one (the project view needs `today`); it is read only when a refresh runs.
 */
export function useAppMetadata(
  selections: { current: MetadataSelections | null },
  onError: (message: string) => void,
) {
  const [days, setDays] = useState<DayOverview[]>([]);
  const [today, setToday] = useState("");
  const [showIgnoredDays, setShowIgnoredDaysState] = useState(
    () => readItem(SHOW_IGNORED_DAYS_KEY) === "1",
  );
  // Refreshes read the flag through the ref, so toggling it does not recreate them.
  const showIgnoredDaysRef = useRef(showIgnoredDays);
  showIgnoredDaysRef.current = showIgnoredDays;
  const [weeks, setWeeks] = useState<WeekOverview[]>([]);
  const [currentWeek, setCurrentWeek] = useState("");
  const [months, setMonths] = useState<MonthOverview[]>([]);
  const [currentMonth, setCurrentMonth] = useState("");
  const [quarters, setQuarters] = useState<QuarterOverview[]>([]);
  const [currentQuarter, setCurrentQuarter] = useState("");
  const [prompts, setPrompts] = useState<PromptItem[]>([]);
  const [projectsOverview, setProjectsOverview] = useState<ProjectsOverview | null>(null);
  const [health, setHealth] = useState<Diagnostics | null>(null);
  // Bumped on every refresh, so report batches re-plan from the new lists.
  const [revision, setRevision] = useState(0);

  const listRequests = useRef({ daily: 0, weekly: 0, monthly: 0, quarterly: 0 });
  const request = useRef(0);
  const refresh = useCallback(async () => {
    const current = ++request.current;
    const lists = { ...listRequests.current };
    const [sidebar, p, po] = await Promise.all([
      api.listSidebar(showIgnoredDaysRef.current),
      api.listPrompts(undefined, true),
      api.listProjectsAndRules(),
    ]);
    if (current !== request.current) return;
    setRevision((r) => r + 1);
    setToday(sidebar.today);
    if (lists.daily === listRequests.current.daily) setDays(sidebar.days);
    setCurrentWeek(sidebar.currentWeek);
    if (lists.weekly === listRequests.current.weekly) setWeeks(sidebar.weeks);
    setCurrentMonth(sidebar.currentMonth);
    if (lists.monthly === listRequests.current.monthly) setMonths(sidebar.months);
    setCurrentQuarter(sidebar.currentQuarter);
    if (lists.quarterly === listRequests.current.quarterly) setQuarters(sidebar.quarters);
    setPrompts(p);
    setProjectsOverview(po);
    const select = selections.current;
    if (!select) return;
    select.setSelectedDate((prev) => {
      if (prev) return prev;
      const hasToday = sidebar.days.some((d) => d.localDate === sidebar.today);
      return hasToday ? sidebar.today : (sidebar.days[0]?.localDate ?? sidebar.today);
    });
    select.setSelectedWeek((prev) => prev || (sidebar.weeks[0]?.week ?? sidebar.currentWeek));
    select.setSelectedMonth(
      (prev) => prev || (sidebar.months[0]?.month ?? sidebar.currentMonth),
    );
    select.setSelectedQuarter(
      (prev) => prev || (sidebar.quarters[0]?.quarter ?? sidebar.currentQuarter),
    );
    select.setSelectedProjectId((prev) =>
      prev !== null && po.projects.some((proj) => proj.id === prev)
        ? prev
        : (po.projects[0]?.id ?? null),
    );
  }, [selections]);

  /** A note edit affects only its own period list. Ignore out-of-order responses. */
  const refreshNotes = useCallback(async (mode: PeriodMode) => {
    const id = ++listRequests.current[mode];
    const full = request.current;
    const latest = () => id === listRequests.current[mode] && full === request.current;
    try {
      const result = await api.listSidebar(showIgnoredDaysRef.current, mode);
      if (!latest()) return;
      switch (mode) {
        case "daily": setDays(result.days); break;
        case "weekly": setWeeks(result.weeks); break;
        case "monthly": setMonths(result.months); break;
        case "quarterly": setQuarters(result.quarters); break;
      }
    } catch (e) {
      onError(errorText(e));
    }
  }, [onError]);

  /** Reload only the sources' parsing health. */
  const healthRequest = useRef(0);
  const refreshHealth = useCallback(async () => {
    const id = ++healthRequest.current;
    const result = await api.diagnostics();
    if (id === healthRequest.current) setHealth(result);
  }, []);

  /** Remember the choice; the caller refreshes to apply it. */
  const setShowIgnoredDays = useCallback((show: boolean) => {
    showIgnoredDaysRef.current = show;
    setShowIgnoredDaysState(show);
    storeItem(SHOW_IGNORED_DAYS_KEY, show ? "1" : "0");
  }, []);

  // The periods each sidebar list plans report batches from.
  const dayPeriods = useMemo(
    () => days.map((d) => ({ key: d.localDate, slices: d.slices, reportStatus: d.reportStatus })),
    [days],
  );
  const weekPeriods = useMemo(
    () => weeks.map((w) => ({ key: w.week, slices: w.slices, reportStatus: w.reportStatus })),
    [weeks],
  );
  const monthPeriods = useMemo(
    () => months.map((m) => ({ key: m.month, slices: m.slices, reportStatus: m.reportStatus })),
    [months],
  );
  const quarterPeriods = useMemo(
    () => quarters.map((q) => ({ key: q.quarter, slices: q.slices, reportStatus: q.reportStatus })),
    [quarters],
  );

  return {
    days,
    today,
    showIgnoredDays,
    setShowIgnoredDays,
    weeks,
    currentWeek,
    months,
    currentMonth,
    quarters,
    currentQuarter,
    prompts,
    projectsOverview,
    health,
    revision,
    refresh,
    refreshNotes,
    refreshHealth,
    dayPeriods,
    weekPeriods,
    monthPeriods,
    quarterPeriods,
  };
}
