// Application shell: wires the sidebar, the active workspace view, the slice drawer and the
// settings modal together. View state and refresh logic live in hooks under `hooks/`.

import React, { useCallback, useEffect, useRef, useState } from "react";
import { useProjectTree } from "./hooks/useProjectTree";
import { Directory } from "./components/project/Directory";
import { TreeEditor } from "./components/project/TreeEditor";
import { CategoryPage } from "./components/project/CategoryPage";
import { api } from "./api";
import { ProjectRollupPanel } from "./components/project/ProjectRollupPanel";
import { ProjectTimeline } from "./components/project/ProjectTimeline";
import { ReportPanel } from "./components/report/ReportPanel";
import { useResizableValue } from "./components/Resizable";
import { resetReportWidth } from "./hooks/useReportWidth";
import { SettingsModal } from "./components/settings/SettingsModal";
import { Sidebar } from "./components/Sidebar";
import { isLayered, monthQuarter, weekMonth } from "./dates";
import { SliceDrawer } from "./components/slices/SliceDrawer";
import { SliceList } from "./components/slices/SliceList";
import { StatsView } from "./components/stats/StatsView";
import { YearNotice } from "./components/year/YearNotice";
import { YearView } from "./components/year/YearView";
import { focusReportSection } from "./components/report/sectionFocus";
import { SearchView } from "./components/SearchView";
import { WorkspaceTabs } from "./components/WorkspaceTabs";
import { useAppMetadata, type MetadataSelections } from "./hooks/useAppMetadata";
import { useAppearance } from "./hooks/useAppearance";
import { useDateRollover } from "./hooks/useDateRollover";
import { useReportBatch } from "./hooks/useReportBatch";
import { useMenuActions } from "./hooks/useMenuActions";
import { useSearchView } from "./hooks/useSearchView";
import { usePeriodView, type PeriodLoaders, type PeriodView } from "./hooks/usePeriodView";
import { usePreDigest } from "./hooks/usePreDigest";
import { useProjectView } from "./hooks/useProjectView";
import { useReportJobs } from "./hooks/useReportJobs";
import { useGenerationWarnings } from "./hooks/useGenerationWarnings";
import { useSliceDrawer } from "./hooks/useSliceDrawer";
import { useStatsView } from "./hooks/useStatsView";
import { useYearNotice } from "./hooks/useYearNotice";
import { useYearView } from "./hooks/useYearView";
import { useUpdateCheck } from "./hooks/useUpdateCheck";
import { UpdateBanner } from "./components/UpdateBanner";
import { ErrorBanner } from "./components/FailureNote";
import type {
  DayWorkbench,
  PeriodMode,
  SettingsTab,
  SliceCard,
  ViewMode,
} from "./types";
import { useLanguage } from "./i18n";
import { DeleteProjectDialog, type DeleteTarget } from "./components/project/DeleteProjectDialog";
import { errorText } from "./errors";

/** Fixed sidebar width: wide enough for the full calendar, not resizable. */
const SIDEBAR_WIDTH = 240;

const DAILY_LOADERS: PeriodLoaders = {
  workbench: api.dayWorkbench,
  reportState: (date, engine) => api.getDailyReportState(date, engine),
};
const WEEKLY_LOADERS: PeriodLoaders = {
  workbench: api.weekWorkbench,
  reportState: api.getWeeklyReportState,
};
const MONTHLY_LOADERS: PeriodLoaders = {
  workbench: api.monthWorkbench,
  reportState: api.getMonthlyReportState,
};
const QUARTERLY_LOADERS: PeriodLoaders = {
  workbench: api.quarterWorkbench,
  reportState: api.getQuarterlyReportState,
};


function activeSliceCount(slices: { ignored: boolean }[] | undefined): number {
  return slices ? slices.filter((s) => !s.ignored).length : 0;
}

/** Load a period view whenever it is shown or its selection changes. */
function useLoadWhenShown(
  shown: boolean,
  view: PeriodView,
  setRuleHint: (hint: null) => void,
  runAction: (fn: () => Promise<void>) => Promise<void>,
) {
  const { selected, refresh } = view;
  useEffect(() => {
    if (shown && selected) {
      setRuleHint(null);
      void runAction(() => refresh(selected));
    }
  }, [shown, selected, refresh, setRuleHint, runAction]);
}

export function App() {
  const { t: tr, reportLanguage } = useLanguage();
  const [viewMode, setViewMode] = useState<ViewMode>("daily");
  const viewModeRef = useRef(viewMode);
  viewModeRef.current = viewMode;
  // The view to go back to when Search is left with Escape.
  const beforeSearchRef = useRef<ViewMode>("daily");
  if (viewMode !== "search") beforeSearchRef.current = viewMode;
  // The view the year in review's close button goes back to.
  const beforeYearRef = useRef<ViewMode>("daily");
  if (viewMode !== "search" && viewMode !== "year") beforeYearRef.current = viewMode;
  const yearCardStepRef = useRef<((step: 1 | -1) => void) | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("appearance");
  const closeSettings = useCallback(() => setSettingsOpen(false), []);
  const search = useSearchView();
  const updates = useUpdateCheck();
  useMenuActions({
    setViewMode: (mode) => {
      setViewMode(mode);
      // Cmd+F also moves focus to the search box when the view is already open.
      if (mode === "search") search.focus();
    },
    openSettings: (tab) => {
      if (tab) setSettingsTab(tab);
      setSettingsOpen(true);
    },
    closeSettings,
    checkUpdates: () => void updates.checkNow(true),
    yearCard: (step) => yearCardStepRef.current?.(step),
  });
  const appearance = useAppearance();
  const drawerSize = useResizableValue("aj-drawer-width", 540, 360, 820);

  // The engine is shared by all report views; refreshes read it through the ref so that
  // changing it does not recreate their callbacks (which would fetch twice).
  const [selectedEngine, setSelectedEngine] = useState("");
  const selectedEngineRef = useRef(selectedEngine);
  selectedEngineRef.current = selectedEngine;

  const [scanning, setScanning] = useState(false);
  const [scanStatus, setScanStatus] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [ruleHint, setRuleHint] = useState<{
    projectId: number;
    projectName: string;
    path: string;
  } | null>(null);

  const runAction = useCallback(async (fn: () => Promise<void>) => {
    setErrorMsg(null);
    try {
      await fn();
    } catch (err) {
      setErrorMsg(errorText(err));
    }
  }, []);

  const selections = useRef<MetadataSelections | null>(null);
  const {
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
    revision: batchRevision,
    refresh: refreshMetadata,
    refreshNotes,
    refreshHealth,
    dayPeriods,
    weekPeriods,
    monthPeriods,
    quarterPeriods,
  } = useAppMetadata(selections, setErrorMsg);

  const jobs = useReportJobs();
  const generationWarnings = useGenerationWarnings();
  const daily = usePeriodView(DAILY_LOADERS, selectedEngineRef, setSelectedEngine);
  const weekly = usePeriodView(WEEKLY_LOADERS, selectedEngineRef, setSelectedEngine);
  const monthly = usePeriodView(MONTHLY_LOADERS, selectedEngineRef, setSelectedEngine);
  const quarterly = usePeriodView(QUARTERLY_LOADERS, selectedEngineRef, setSelectedEngine);
  const project = useProjectView(today);
  const navigation = useProjectTree(projectsOverview);
  const { tree, category, editor, edit } = navigation;
  const openCategory = (id: number, expand = true) => {
    if (expand && viewMode === "projects" && category?.id === id) {
      navigation.toggle(id, !navigation.expanded(id));
      return;
    }
    navigation.openCategory(id, expand);
    setViewMode("projects");
  };
  const stats = useStatsView();
  const year = useYearView();
  const yearNotice = useYearNotice(today);
  const drawer = useSliceDrawer(runAction);

  selections.current = {
    setSelectedDate: daily.setSelected,
    setSelectedWeek: weekly.setSelected,
    setSelectedMonth: monthly.setSelected,
    setSelectedQuarter: quarterly.setSelected,
    setSelectedProjectId: project.setSelectedId,
  };

  const refreshAfterReport = async (type: PeriodMode, keys: string[]) => {
    await refreshMetadata();
    const shown = viewModeRef.current;
    if (shown === "daily" && type === shown && keys.includes(daily.selectedRef.current)) {
      await daily.refresh(daily.selectedRef.current);
    } else if (shown === "weekly" && type === shown && keys.includes(weekly.selectedRef.current)) {
      await weekly.refresh(weekly.selectedRef.current);
    } else if (shown === "monthly") {
      const month = monthly.selectedRef.current;
      if ((type === "monthly" && keys.includes(month)) || (type === "weekly" && keys.some((key) => weekMonth(key) === month))) {
        await monthly.refresh(month);
      }
    } else if (shown === "quarterly") {
      const quarter = quarterly.selectedRef.current;
      if ((type === "quarterly" && keys.includes(quarter)) || (type === "monthly" && keys.some((key) => monthQuarter(key) === quarter))) {
        await quarterly.refresh(quarter);
      }
    }
  };

  const refreshCurrent = useCallback(async () => {
    await refreshMetadata();
    if (viewMode === "daily") {
      await daily.refresh(daily.selected);
    } else if (viewMode === "weekly") {
      await weekly.refresh(weekly.selected);
    } else if (viewMode === "monthly") {
      await monthly.refresh(monthly.selected);
    } else if (viewMode === "quarterly") {
      await quarterly.refresh(quarterly.selected);
    } else if (viewMode === "projects" && project.selectedId !== null) {
      await project.refresh();
    } else if (viewMode === "stats") {
      await stats.refresh(stats.range, stats.includeIgnored);
    } else if (viewMode === "search") {
      await search.refresh();
    } else if (viewMode === "year") {
      await year.refresh();
    }
  }, [
    refreshMetadata,
    viewMode,
    daily.refresh,
    daily.selected,
    weekly.refresh,
    weekly.selected,
    monthly.refresh,
    monthly.selected,
    quarterly.refresh,
    quarterly.selected,
    project.refresh,
    project.selectedId,
    search.refresh,
    stats.refresh,
    stats.range,
    stats.includeIgnored,
  ]);

  const batchInputs = {
    revision: batchRevision,
    engine: selectedEngine,
    generating: jobs.jobs,
    setErrorMsg,
    startJob: jobs.startJob,
    finishJob: jobs.finishJob,
    refreshAfterReport,
    refreshCurrent,
    setWarnings: generationWarnings.setWarnings,
  };
  const dayBatch = useReportBatch({
    ...batchInputs, reportType: "daily", periods: dayPeriods, prompt: daily.prompt,
  });
  const weekBatch = useReportBatch({
    ...batchInputs, reportType: "weekly", periods: weekPeriods, prompt: weekly.prompt,
  });
  const monthBatch = useReportBatch({
    ...batchInputs, reportType: "monthly", periods: monthPeriods, prompt: monthly.prompt,
  });
  const quarterBatch = useReportBatch({
    ...batchInputs, reportType: "quarterly", periods: quarterPeriods, prompt: quarterly.prompt,
  });

  // Prompts, defaults, digests and estimates depend on the report language: reload them
  // when it changes (not on the first render, which loads them anyway).
  const reportLanguageRef = useRef(reportLanguage);
  useEffect(() => {
    if (reportLanguageRef.current === reportLanguage) return;
    reportLanguageRef.current = reportLanguage;
    void runAction(refreshCurrent);
  }, [reportLanguage, runAction, refreshCurrent]);

  /** Run a change, then refresh the current view (and the open slice drawer if asked). */
  const mutate = (fn: () => Promise<unknown>, refreshDrawer = false) =>
    runAction(async () => {
      await fn();
      await refreshCurrent();
      if (refreshDrawer) await drawer.refreshIfOpen();
    });

  useEffect(() => {
    if (settingsOpen && settingsTab === "system") void runAction(refreshHealth);
  }, [settingsOpen, settingsTab, refreshHealth, runAction, batchRevision]);

  const preDigest = usePreDigest({
    inspectAgents: settingsOpen && settingsTab === "agents",
    allowed: viewMode === "daily" && !settingsOpen && !jobs.anyRunning && !scanning,
    workbench: daily.workbench,
    engine: selectedEngine,
    refreshDailyView: daily.refresh,
    runAction,
  });

  useEffect(() => {
    void runAction(refreshMetadata);
  }, [refreshMetadata, runAction]);

  // When the logical day rolls over only "today" and the current week/month/quarter move; the selected
  // day stays put, since the previous evening's log is often finished after midnight.
  useDateRollover(() => void runAction(refreshMetadata));

  const periodViews: Record<PeriodMode, PeriodView> = { daily, weekly, monthly, quarterly };
  useLoadWhenShown(viewMode === "daily", daily, setRuleHint, runAction);
  useLoadWhenShown(viewMode === "weekly", weekly, setRuleHint, runAction);
  useLoadWhenShown(viewMode === "monthly", monthly, setRuleHint, runAction);
  useLoadWhenShown(viewMode === "quarterly", quarterly, setRuleHint, runAction);

  useEffect(() => {
    if (viewMode === "projects" && project.selectedId !== null) {
      void runAction(project.refresh);
    }
  }, [viewMode, project.selectedId, project.refresh, runAction]);

  useEffect(() => {
    if (viewMode === "stats") {
      setRuleHint(null);
      drawer.close();
      void runAction(() => stats.refreshActivity(stats.range, stats.includeIgnored));
    }
  }, [viewMode, stats.range, stats.includeIgnored, stats.refreshActivity, drawer.close, runAction]);

  useEffect(() => {
    if (viewMode !== "stats") return;
    void stats.refreshLantai(stats.range);
    return stats.cancelLantai;
  }, [viewMode, stats.range, stats.refreshLantai, stats.cancelLantai]);

  useEffect(() => {
    if (viewMode === "year") {
      setRuleHint(null);
      drawer.close();
      void runAction(() => year.refresh());
    }
  }, [viewMode, year.refresh, drawer.close, runAction]);

  // ---- Navigation -------------------------------------------------------

  const openDay = (date: string, showReport = false) => {
    daily.setSelected(date);
    setViewMode("daily");
    if (showReport) daily.setPane("report");
  };
  const openWeek = (week: string, showReport = false) => {
    weekly.setSelected(week);
    setViewMode("weekly");
    if (showReport) weekly.setPane("report");
  };
  const openMonth = (month: string, showReport = false) => {
    monthly.setSelected(month);
    setViewMode("monthly");
    if (showReport) monthly.setPane("report");
  };
  const openQuarter = (quarter: string, showReport = false) => {
    quarterly.setSelected(quarter);
    setViewMode("quarterly");
    if (showReport) quarterly.setPane("report");
  };
  /** Open a period of any kind by its key: a date, week, month or quarter. */
  const openPeriodKey = (key: string, showReport = true) => {
    if (/^\d{4}-Q[1-4]$/.test(key)) openQuarter(key, showReport);
    else if (/^\d{4}-W\d{2}$/.test(key)) openWeek(key, showReport);
    else if (/^\d{4}-\d{2}$/.test(key)) openMonth(key, showReport);
    else openDay(key, showReport);
  };
  const openProject = (id: number, showReport = false) => {
    navigation.openProject(id);
    project.setSelectedId(id);
    setViewMode("projects");
    if (showReport) project.setPane("rollup");
  };
  // From a day, week, month or quarter report: the project's roll-up at that same granularity.
  const openProjectReport = (projectId: number, granularity: PeriodMode) => {
    project.setGranularity(granularity);
    openProject(projectId, true);
  };

  // ---- Actions ----------------------------------------------------------

  const handleToggleShowIgnoredDays = () => {
    setShowIgnoredDays(!showIgnoredDays);
    void runAction(refreshMetadata);
  };

  const generatePeriod = async (mode: PeriodMode, view: PeriodView, period: string, update = false) => {
    jobs.startJob(period, isLayered(mode) ? "stage2" : "stage1");
    generationWarnings.clearWarnings(period);
    const common = { prompt: view.prompt || null, engine: selectedEngine || null, update };
    try {
      const r = await api.generatePeriodReport(mode, period, common);
      console.debug(`[report ${period}] completed`, r);
      generationWarnings.setWarnings(period, r.warnings, r.versionId);
    } catch (err) {
      const msg = errorText(err);
      // A cancel the user asked for is not an error.
      if (!msg.includes("was cancelled")) setErrorMsg(`${period}: ${msg}`);
    } finally {
      jobs.finishJob(period);
    }
    await runAction(() => refreshAfterReport(mode, [period]));
  };

  // One scan at a time: a scan asked for while one runs (a folder change in the settings) runs
  // once more when it ends, so it still reads the new folders.
  const scanState = useRef({ running: false, again: false });
  const handleScan = async () => {
    const state = scanState.current;
    if (state.running) {
      state.again = true;
      return;
    }
    state.running = true;
    setScanning(true);
    try {
      do {
        state.again = false;
        await runAction(async () => {
          const r = await api.scanSessions();
          setScanStatus(tr.scan.result(r.filesParsed, r.newTurns, r.newSuggestions));
          preDigest.afterScan();
          await refreshCurrent();
        });
      } while (state.again);
    } finally {
      state.running = false;
      setScanning(false);
    }
  };

  const handleBatchAssign = (sessionIds: number[], projectId: number | null) =>
    mutate(() => api.assignSessions(sessionIds, projectId), true);

  const handleBatchUnassign = (sessionIds: number[]) =>
    mutate(async () => {
      await api.unassignSessions(sessionIds);
      setRuleHint(null);
    }, true);

  const handleBatchSetIgnoreState = (sliceIds: number[], state: "ignored" | "included") =>
    mutate(() => api.setSliceIgnoreStates(sliceIds, state), true);

  /** Assign a session; offers a path rule when its directory is not covered yet. */
  const assignSession = async (
    sessionId: number,
    projectId: number | null,
    projectName: string | null,
  ) => {
    const res = await api.assignSessions([sessionId], projectId);
    setRuleHint(
      res.uncoveredPath && projectId !== null && projectName
        ? { projectId, projectName, path: res.uncoveredPath }
        : null,
    );
  };

  const handleAcceptSuggestions = (sessionIds: number[]) =>
    mutate(() => api.acceptSuggestions({ sessionIds }), true);

  // ---- Rendering --------------------------------------------------------

  const renderSliceList = (wb: DayWorkbench, switcher: React.ReactNode, showDate: boolean) => (
    <SliceList
      date={wb.date}
      showDate={showDate}
      workspaceSwitcher={switcher}
      slices={wb.slices}
      projects={wb.projects}
      selectedSliceId={drawer.sliceId}
      onOpenSlice={(id) => void drawer.open(id)}
      onAssignSession={(sessionId, projectId) =>
        mutate(
          () =>
            assignSession(
              sessionId,
              projectId,
              wb.projects.find((p) => p.id === projectId)?.name ?? null,
            ),
          true,
        )
      }
      onAssignSlice={(sliceId, projectId) =>
        mutate(() => api.assignSlice(sliceId, projectId), true)
      }
      onUnassignSession={(sessionId) => handleBatchUnassign([sessionId])}
      onAcceptSuggestion={handleAcceptSuggestions}
      onBatchAssign={handleBatchAssign}
      onBatchUnassign={handleBatchUnassign}
      onBatchSetIgnoreState={handleBatchSetIgnoreState}
      onQuickCreateProject={(name, description, slice, categoryId, icon) =>
        mutate(async () => {
          const projectId = await api.createProject({ name, description, categoryId, icon });
          if (!slice) return;
          if (slice.projectOverrideId !== null) await api.assignSlice(slice.id, projectId);
          else await assignSession(slice.sessionId, projectId, name);
        }, true)
      }
      ruleHint={ruleHint}
      onCreatePathRule={(projectId, path, autoApply) =>
        mutate(async () => {
          await api.addRule({
            projectId,
            ruleType: "path_prefix",
            targetField: null,
            pattern: path,
            autoApply,
          });
          setRuleHint(null);
        })
      }
      onDismissRuleHint={() => setRuleHint(null)}
      onToggleSliceIgnore={(slice: SliceCard) =>
        mutate(
          () => api.setSliceIgnoreStates([slice.id], slice.ignored ? "included" : "ignored"),
          true,
        )
      }
    />
  );

  const renderPeriod = (mode: PeriodMode, view: PeriodView) => {
    const wb = view.workbench;
    if (!wb) return null;
    const period = wb.date;
    const hasSessions = wb.slices.length > 0;
    const switcher = hasSessions && (
      <WorkspaceTabs
        label={tr.workspace.viewLabel(mode)}
        tabs={[
          { key: "report", label: tr.workspace.report },
          { key: "sessions", label: tr.workspace.sessions(activeSliceCount(wb.slices)) },
        ]}
        active={view.pane}
        onChange={view.setPane}
      />
    );
    if (hasSessions && view.pane === "sessions") return renderSliceList(wb, switcher, mode !== "daily");
    const report = { reportType: mode, periodKey: period, projectId: null };
    return (
      <ReportPanel
        kind={mode}
        date={period}
        onOpenProject={(id) => openProjectReport(id, mode)}
        onOpenPart={isLayered(mode) ? (key) => openPeriodKey(key) : undefined}
        workspaceSwitcher={switcher}
        reportState={view.reportState}
        prompts={wb.prompts}
        engines={wb.engines}
        defaultEngine={wb.defaultEngine}
        selectedPrompt={view.prompt}
        selectedEngine={selectedEngine}
        onSelectPrompt={view.setPrompt}
        onSelectEngine={(engine) => {
          setSelectedEngine(engine);
          void runAction(() => view.refresh(period, engine));
        }}
        generating={period in jobs.jobs}
        genStage={jobs.jobs[period] ?? null}
        generationWarnings={generationWarnings.byPeriod[period]}
        onDismissWarnings={() => generationWarnings.clearWarnings(period)}
        onGenerate={(update) => generatePeriod(mode, view, period, update)}
        onCancel={() => api.cancelReportGeneration(period)}
        onSaveEdit={(markdown) => mutate(() => api.saveReportEdit({ ...report, markdown }))}
        onSetStatus={(status) => mutate(() => api.setReportStatus({ ...report, status }))}
        onRestoreVersion={(versionId) =>
          mutate(() => api.restoreReportVersion({ ...report, versionId }))
        }
        onExport={(params) =>
          api.exportReport({ reportType: mode, periodKey: period, projectName: null, ...params })
        }
        onSelectAnchor={(sliceId, turnIndex) => void drawer.open(sliceId, turnIndex)}
        onOpenSessions={hasSessions ? () => view.setPane("sessions") : undefined}
        onOpenPeriod={(key) => openPeriodKey(key)}
        onError={setErrorMsg}
        onNotesChanged={() => refreshNotes(mode)}
      />
    );
  };

  const [deleteTarget, setDeleteTarget] = useState<DeleteTarget | null>(null);
  const setProjectArchived = (id: number, archived: boolean) =>
    mutate(() => api.setProjectArchived(id, archived));
  const requestDeleteProject = (id: number) => {
    const p = projectsOverview?.projects.find((x) => x.id === id);
    if (p) setDeleteTarget({ id: p.id, name: p.name, archived: p.archived });
  };
  const deleteProject = (id: number) =>
    runAction(async () => {
      setDeleteTarget(null);
      await api.deleteProject(id);
      if (project.selectedId === id) project.clear();
      await refreshCurrent();
    });

  const renderProject = () => {
    const pwb = project.workbench;
    const rollup = project.rollup;
    const switcher = (
      <WorkspaceTabs
        label={tr.workspace.projectViewLabel}
        tabs={[
          { key: "rollup", label: tr.workspace.report },
          { key: "timeline", label: tr.workspace.sessions(activeSliceCount(pwb?.slices)) },
        ]}
        active={project.pane}
        onChange={project.setPane}
      />
    );
    const current = pwb?.project ?? null;
    const menu = {
      rulesCount: pwb?.rules.length ?? 0,
      archived: current?.archived ?? false,
      onManage: project.openManage,
      onSetArchived: (archived: boolean) => {
        if (current) void setProjectArchived(current.id, archived);
      },
      onDelete: () => {
        if (current) requestDeleteProject(current.id);
      },
    };
    if (project.pane === "rollup" && rollup) {
      return (
        <ProjectRollupPanel
          rollup={rollup}
          workspaceSwitcher={switcher}
          range={project.range}
          onChangeRange={project.setRange}
          onChangeGranularity={project.setGranularity}
          onExport={(params) =>
            api.exportReport({
              reportType: "project",
              periodKey: rollup.periodKey,
              projectName: rollup.projectName,
              ...params,
            })
          }
          onJumpToPeriod={(period) => openPeriodKey(period)}
          onOpenPeriod={(key) => openPeriodKey(key)}
          onSelectAnchor={(sliceId, turnIndex) => void drawer.open(sliceId, turnIndex)}
          menu={menu}
          onError={setErrorMsg}
          onNotesChanged={() => refreshNotes(rollup.granularity)}
        />
      );
    }
    if (!pwb) {
      return (
        <section className="panel">
          <div className="empty-state">{tr.workspace.selectProject}</div>
        </section>
      );
    }
    return (
      <ProjectTimeline
        workbench={pwb}
        manage={project.manage}
        menu={menu}
        workspaceSwitcher={switcher}
        granularity={project.granularity}
        range={project.range}
        onChangeRange={project.setRange}
        selectedSliceId={drawer.sliceId}
        onOpenSlice={(id) => void drawer.open(id)}
        onRenameAndDescribe={(projectId, newName, description) =>
          mutate(async () => {
            if (newName !== pwb.project.name) await api.renameProject(projectId, newName);
            await api.describeProject(projectId, description);
          })
        }
        onAcceptSuggestion={handleAcceptSuggestions}
        onBatchAssign={handleBatchAssign}
        onBatchUnassign={handleBatchUnassign}
        onBatchSetIgnoreState={handleBatchSetIgnoreState}
        onAddRule={(params) => mutate(() => api.addRule(params))}
        onDeleteRule={(id) => mutate(() => api.deleteRule(id))}
        onSetRuleAuto={(id, autoApply) => mutate(() => api.setRuleAuto(id, autoApply))}
      />
    );
  };

  const exitSearch = useCallback(() => setViewMode(beforeSearchRef.current), []);
  const openReport = (kind: string, periodKey: string) => {
    if (kind === "weekly") openWeek(periodKey, true);
    else if (kind === "monthly") openMonth(periodKey, true);
    else if (kind === "quarterly") openQuarter(periodKey, true);
    else openDay(periodKey, true);
  };

  const renderWorkspace = () => {
    if (viewMode === "search") {
      return (
        <SearchView
          search={search}
          projects={projectsOverview?.projects ?? []}
          agents={preDigest.switches}
          onOpenReport={openReport}
          onOpenSlice={(sliceId, turnIndex) => void drawer.open(sliceId, turnIndex)}
          drawerOpen={drawer.detail !== null || drawer.loading}
          onExit={exitSearch}
        />
      );
    }
    if (viewMode === "year") {
      return (
        <YearView
          years={year.years}
          year={year.year}
          data={year.data}
          narrative={year.narrative}
          loading={year.loading}
          job={year.job}
          error={year.error}
          onSelectYear={(y) => void runAction(() => year.refresh(y))}
          onOpenDay={(date) => openDay(date)}
          onOpenAnchor={({ month, projectId }) => {
            openMonth(month, true);
            const name = projectsOverview?.projects.find((p) => p.id === projectId)?.name;
            if (name) focusReportSection(name);
          }}
          onGenerate={year.generate}
          onAnotherMotto={year.anotherMotto}
          versions={year.versions}
          onOpenHistory={() => void year.openHistory()}
          onCloseHistory={year.closeHistory}
          onRestoreVersion={(id) => void year.restoreVersion(id)}
          onStop={year.stop}
          onClose={() => setViewMode(beforeYearRef.current)}
          cardStepRef={yearCardStepRef}
        />
      );
    }
    if (viewMode === "stats") {
      return (
        <StatsView
          onOpenYear={() => setViewMode("year")}
          stats={stats.data}
          loading={stats.loading}
          range={stats.range}
          includeIgnored={stats.includeIgnored}
          onChangeRange={stats.setRange}
          onToggleIncludeIgnored={stats.setIncludeIgnored}
          onJumpToDay={(date) => openDay(date)}
          onJumpToWeek={(week) => openWeek(week)}
          onJumpToMonth={(month) => openMonth(month)}
          onJumpToQuarter={(quarter) => openQuarter(quarter)}
          onJumpToProject={(projectId) => openProject(projectId, true)}
          lantai={stats.lantai}
          lantaiLoading={stats.lantaiLoading}
          lantaiError={stats.lantaiError}
        />
      );
    }
    const content =
      viewMode === "projects" ? (
        category ? (
          <CategoryPage category={category} onSelect={openProject} />
        ) : project.rollup || project.workbench ? (
          renderProject()
        ) : null
      ) : (
        renderPeriod(viewMode, periodViews[viewMode])
      );
    if (content) return content;
    const selected = viewMode === "projects" ? project.selectedId : periodViews[viewMode].selected;
    return (
      <section className="panel">
        <div className="empty-state">
          {selected && !errorMsg
            ? tr.common.loading
            : viewMode === "projects"
              ? tr.workspace.selectProject
              : tr.workspace.selectPeriod(viewMode)}
        </div>
      </section>
    );
  };

  return (
    <Directory.Provider
      value={{
        ...tree,
        expanded: navigation.expanded,
        toggle: navigation.toggle,
        target: navigation.target,
        revealed: () => navigation.reveal(null),
        selected: category?.id ?? null,
        open: openCategory,
        edit,
        refresh: () => void runAction(refreshCurrent),
        change: mutate,
      }}
    >
      <div className="app-shell">
        {editor && (
          <TreeEditor
            editor={editor}
            close={() => edit(null)}
            select={openProject}
            refresh={() => runAction(refreshCurrent)}
          />
        )}
        {viewMode !== "year" && (
          <Sidebar
            width={SIDEBAR_WIDTH}
            viewMode={viewMode}
            onViewModeChange={setViewMode}
            days={days}
            today={today}
            selectedDate={daily.selected}
            generating={jobs.jobs}
            onSelectDate={(d) => openDay(d)}
            showIgnoredDays={showIgnoredDays}
            onToggleShowIgnoredDays={handleToggleShowIgnoredDays}
            batches={{
              daily: dayBatch,
              weekly: weekBatch,
              monthly: monthBatch,
              quarterly: quarterBatch,
            }}
            weeks={weeks}
            currentWeek={currentWeek}
            selectedWeek={weekly.selected}
            onSelectWeek={(w) => openWeek(w)}
            months={months}
            currentMonth={currentMonth}
            selectedMonth={monthly.selected}
            onSelectMonth={(m) => openMonth(m)}
            quarters={quarters}
            currentQuarter={currentQuarter}
            selectedQuarter={quarterly.selected}
            onSelectQuarter={(q) => openQuarter(q)}
            selectedProjectId={project.selectedId}
            onSelectProject={(id) => openProject(id)}
            scanning={scanning}
            scanStatus={scanStatus}
            onScan={() => void handleScan()}
            onOpenSettings={() => setSettingsOpen(true)}
          />
        )}

        {viewMode !== "year" && <div className="pane-divider" aria-hidden />}

        <main className="main-area">
          {updates.banner && (
            <UpdateBanner
              banner={updates.banner}
              onDismiss={updates.dismissBanner}
              onSkip={updates.skipVersion}
            />
          )}
          {yearNotice.year !== null && viewMode !== "year" && (
            <YearNotice
              year={yearNotice.year}
              onOpen={() => {
                const y = yearNotice.year!;
                yearNotice.dismiss();
                setViewMode("year");
                void runAction(() => year.refresh(y));
              }}
              onDismiss={yearNotice.dismiss}
            />
          )}
          {errorMsg && (
            <ErrorBanner
              message={errorMsg}
              onDismiss={() => setErrorMsg(null)}
              onOpenModels={() => {
                setSettingsTab("models");
                setSettingsOpen(true);
              }}
            />
          )}
          <div className="single-pane">{renderWorkspace()}</div>
        </main>

        <SliceDrawer
          key={drawer.sliceId}
          onFollow={drawer.follow}
          onBack={drawer.back}
          restore={drawer.restore}
          sourceError={drawer.sourceError}
          width={drawerSize.value}
          onResizeStart={drawerSize.startDrag(
            (ev, startVal, startX) => startVal + (startX - ev.clientX),
          )}
          detail={drawer.detail}
          loading={drawer.loading}
          projects={
            daily.workbench?.projects ??
            weekly.workbench?.projects ??
            monthly.workbench?.projects ??
            quarterly.workbench?.projects ??
            project.workbench?.projects ??
            []
          }
          highlightTurn={drawer.highlightTurn}
          digesting={preDigest.digesting}
          currentModel={
            selectedEngine ||
            (daily.workbench ?? weekly.workbench ?? monthly.workbench ?? quarterly.workbench)
              ?.defaultEngine ||
            null
          }
          onClose={drawer.close}
          onJumpToTurn={drawer.jumpToTurn}
          onSaveNote={(sessionId, note) => mutate(() => api.setSessionNote(sessionId, note), true)}
          onSetSliceIgnoreState={(sliceId, state) =>
            mutate(() => api.setSliceIgnoreStates([sliceId], state), true)
          }
          onAssignSliceOnly={(sliceId, projectId) =>
            mutate(() => api.assignSlice(sliceId, projectId), true)
          }
          onDigestSlice={async (sliceId) => {
            preDigest.setDigesting(true);
            try {
              await mutate(() => api.digestSliceNow(sliceId, selectedEngine || null, "manual"), true);
            } finally {
              preDigest.setDigesting(false);
            }
          }}
        />

        {deleteTarget && (
          <DeleteProjectDialog
            target={deleteTarget}
            onClose={() => setDeleteTarget(null)}
            onDelete={() => void deleteProject(deleteTarget.id)}
            onArchive={() => {
              setDeleteTarget(null);
              void setProjectArchived(deleteTarget.id, true);
            }}
          />
        )}
        <SettingsModal
          open={settingsOpen}
          onClose={closeSettings}
          tab={settingsTab}
          onChangeTab={setSettingsTab}
          theme={appearance.theme}
          appliedTheme={appearance.appliedTheme}
          followSystem={appearance.followSystem}
          onChangeTheme={appearance.setTheme}
          onChangeFollowSystem={appearance.setFollowSystem}
          corners={appearance.corners}
          onChangeCorners={appearance.setCorners}
          density={appearance.density}
          onChangeDensity={appearance.setDensity}
          layoutSizes={{ drawer: drawerSize.value }}
          onResetLayout={() => {
            drawerSize.reset();
            resetReportWidth();
            appearance.setDensity("default");
          }}
          prompts={prompts}
          onCreatePrompt={(kind, name, body) => mutate(() => api.createPrompt(kind, name, body))}
          onUpdatePrompt={(id, body) => mutate(() => api.updatePrompt(id, body))}
          onRenamePrompt={(id, newName) => mutate(() => api.renamePrompt(id, newName))}
          onDeletePrompt={(id) => mutate(() => api.deletePrompt(id))}
          onSetDefaultPrompt={(id) => mutate(() => api.setDefaultPrompt(id))}
          projectsOverview={projectsOverview}
          onCreateProject={(params) => mutate(() => api.createProject(params))}
          onRenameProject={(id, newName) => mutate(() => api.renameProject(id, newName))}
          onDescribeProject={(id, description) =>
            mutate(() => api.describeProject(id, description))
          }
          onDeleteProject={requestDeleteProject}
          onSetProjectArchived={(id, archived) => void setProjectArchived(id, archived)}
          onAddRule={(params) => mutate(() => api.addRule(params))}
          onDeleteRule={(id) => mutate(() => api.deleteRule(id))}
          onSetRuleAuto={(id, autoApply) => mutate(() => api.setRuleAuto(id, autoApply))}
          health={health}
          onRefreshHealth={() => runAction(refreshHealth)}
          onModelsChanged={(change) =>
            runAction(async () => {
              // Re-adopt the (possibly new) default; a renamed or deleted alias must not linger.
              if (change === "models") {
                selectedEngineRef.current = "";
                setSelectedEngine("");
              }
              await refreshCurrent();
              await drawer.refreshIfOpen();
            })
          }
          agentSources={preDigest.agentSources}
          agentSwitches={preDigest.switches}
          onUpdateAgent={(agent, enabled, preDigestOn) =>
            runAction(async () => {
              preDigest.updateSwitches(await api.setAgentSettings(agent, enabled, preDigestOn));
            })
          }
          onSetAgentFolders={async (agent, roots, includeDefault) => {
            let enabled = false;
            await runAction(async () => {
              const next = await api.setAgentFolders(agent, roots, includeDefault);
              preDigest.updateAgentSources(next);
              enabled = next.some((a) => a.agent === agent && a.enabled);
            });
            // Read the new folders now; sessions already stored stay either way.
            if (enabled) void handleScan();
          }}
          idleStatus={preDigest.idleStatus}
          onDayBoundaryChanged={refreshCurrent}
          updates={updates}
        />
      </div>
    </Directory.Provider>
  );
}
