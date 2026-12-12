// Left sidebar: view switcher, the calendar and period list of the current browse mode
// (days, weeks, months, quarters or projects), and the footer actions. The pieces live in `sidebar/`;
// this component owns the calendar cursor so lists and calendar stay in step.

import { useEffect, useState } from "react";
import type { ReportBatch } from "../hooks/useReportBatch";
import { useT } from "../i18n";
import type {
  DayOverview,
  GenStage,
  MonthOverview,
  PeriodMode,
  ProjectSummary,
  QuarterOverview,
  ViewMode,
  WeekOverview,
} from "../types";
import { DayList } from "./sidebar/DayList";
import { MonthList, QuarterList, WeekList } from "./sidebar/PeriodLists";
import { ProjectsSection } from "./sidebar/ProjectsSection";
import { SidebarCalendar } from "./sidebar/SidebarCalendar";
import { SidebarFooter } from "./sidebar/SidebarFooter";
import { currentYearMonth, weekMonth } from "../dates";
import { DayIcon, MonthIcon, ProjectsIcon, QuarterIcon, WeekIcon } from "./icons";

type BrowseViewMode = Exclude<ViewMode, "stats" | "year" | "search">;

const TIME_MODES = ["daily", "weekly", "monthly", "quarterly"] as const;
const TIME_ICONS = { daily: DayIcon, weekly: WeekIcon, monthly: MonthIcon, quarterly: QuarterIcon };

function isBrowseMode(m: ViewMode): m is BrowseViewMode {
  return m !== "stats" && m !== "year" && m !== "search";
}

interface SidebarProps {
  width: number;
  viewMode: ViewMode;
  onViewModeChange: (mode: ViewMode) => void;
  days: DayOverview[];
  today: string;
  selectedDate: string;
  generating: Record<string, GenStage>;
  onSelectDate: (date: string) => void;
  showIgnoredDays: boolean;
  onToggleShowIgnoredDays: () => void;
  batches: Record<PeriodMode, ReportBatch>;
  weeks: WeekOverview[];
  currentWeek: string;
  selectedWeek: string;
  onSelectWeek: (week: string) => void;
  months: MonthOverview[];
  currentMonth: string;
  selectedMonth: string;
  onSelectMonth: (month: string) => void;
  quarters: QuarterOverview[];
  currentQuarter: string;
  selectedQuarter: string;
  onSelectQuarter: (quarter: string) => void;
  projects: ProjectSummary[];
  selectedProjectId: number | null;
  onSelectProject: (id: number) => void;
  onRenameProject: (id: number, newName: string) => Promise<void>;
  onReorderProjects: (ids: number[]) => Promise<void>;
  onSetProjectArchived: (id: number, archived: boolean) => void;
  onQuickCreateProject: (
    name: string,
    description: string | null,
  ) => Promise<void>;
  scanning: boolean;
  scanStatus: string | null;
  onScan: () => void;
  onOpenSettings: () => void;
  onOpenYear: (year: number) => void;
}

export function Sidebar(props: SidebarProps) {
  const {
    viewMode,
    onViewModeChange,
    today,
    selectedDate,
    selectedWeek,
    currentWeek,
    selectedMonth,
    currentMonth,
    selectedQuarter,
    currentQuarter,
  } = props;
  const tr = useT();
  const [month, setMonth] = useState(
    () => (selectedDate || today).slice(0, 7) || currentYearMonth(),
  );
  const [year, setYear] = useState(
    () => (selectedMonth || currentMonth || today).slice(0, 4) || String(new Date().getFullYear()),
  );

  // Stats and Search are shown beside the sidebar; the sidebar keeps showing the last browse mode.
  const [lastBrowseMode, setLastBrowseMode] = useState<BrowseViewMode>("daily");
  useEffect(() => {
    if (isBrowseMode(viewMode)) setLastBrowseMode(viewMode);
  }, [viewMode]);
  const browseMode: BrowseViewMode = isBrowseMode(viewMode) ? viewMode : lastBrowseMode;


  // Move the calendar to the selection whenever it or the mode changes.
  useEffect(() => {
    if (browseMode === "monthly") {
      const ym = selectedMonth || currentMonth;
      if (/^\d{4}-\d{2}$/.test(ym)) setYear(ym.slice(0, 4));
    } else if (browseMode === "quarterly") {
      const q = selectedQuarter || currentQuarter;
      if (/^\d{4}-Q[1-4]$/.test(q)) setYear(q.slice(0, 4));
    } else if (browseMode === "weekly") {
      const wm = weekMonth(selectedWeek || currentWeek);
      if (wm) setMonth(wm);
    } else if (selectedDate) {
      setMonth(selectedDate.slice(0, 7));
    } else if (today) {
      setMonth(today.slice(0, 7));
    }
  }, [
    browseMode,
    selectedDate,
    today,
    selectedWeek,
    currentWeek,
    selectedMonth,
    currentMonth,
    selectedQuarter,
    currentQuarter,
  ]);

  const activeMonth = /^\d{4}-\d{2}$/.test(month)
    ? month
    : (selectedDate || today).slice(0, 7) || currentYearMonth();
  const activeYear = /^\d{4}$/.test(year)
    ? year
    : (selectedMonth || currentMonth || today).slice(0, 4) || String(new Date().getFullYear());

  return (
    <aside className="sidebar" style={{ width: `${props.width}px` }}>
      {/* Time views (day, week, month, quarter), then the project view. */}
      <div className="view-switch" role="tablist">
        <div className="pill-group">
          {TIME_MODES.map((mode) => {
            const Icon = TIME_ICONS[mode];
            return (
              <button
                key={mode}
                type="button"
                role="tab"
                aria-selected={viewMode === mode}
                aria-label={tr.views[mode]}
                data-tip={tr.views[mode]}
                data-tip-align={mode === "daily" ? "start" : undefined}
                className={`pill ${viewMode === mode ? "active" : ""}`}
                onClick={() => onViewModeChange(mode)}
              >
                <Icon />
              </button>
            );
          })}
        </div>
        <span className="view-switch-sep" aria-hidden="true" />
        <div className="pill-group view-switch-projects">
          <button
            type="button"
            role="tab"
            aria-selected={viewMode === "projects"}
            aria-label={tr.views.projects}
            data-tip={tr.views.projects}
            data-tip-align="end"
            className={`pill ${viewMode === "projects" ? "active" : ""}`}
            onClick={() => onViewModeChange("projects")}
          >
            <ProjectsIcon />
          </button>
        </div>
      </div>

      {browseMode !== "projects" && (
        <SidebarCalendar
          mode={browseMode}
          month={activeMonth}
          setMonth={setMonth}
          year={activeYear}
          setYear={setYear}
          today={today}
          days={props.days}
          selectedDate={selectedDate}
          onSelectDate={props.onSelectDate}
          weeks={props.weeks}
          currentWeek={currentWeek}
          selectedWeek={selectedWeek}
          onSelectWeek={props.onSelectWeek}
          months={props.months}
          currentMonth={currentMonth}
          selectedMonth={selectedMonth}
          onSelectMonth={props.onSelectMonth}
          quarters={props.quarters}
          currentQuarter={currentQuarter}
          selectedQuarter={selectedQuarter}
          onSelectQuarter={props.onSelectQuarter}
          onOpenYear={props.onOpenYear}
        />
      )}

      {browseMode === "daily" ? (
        <DayList
          days={props.days}
          today={today}
          currentWeek={currentWeek}
          selectedDate={selectedDate}
          generating={props.generating}
          onOpenDate={(date) => {
            setMonth(date.slice(0, 7));
            props.onSelectDate(date);
          }}
          showIgnoredDays={props.showIgnoredDays}
          onToggleShowIgnoredDays={props.onToggleShowIgnoredDays}
          escapeCloses={viewMode === "daily"}
          batch={props.batches.daily}
        />
      ) : browseMode === "weekly" ? (
        <WeekList
          weeks={props.weeks}
          current={currentWeek}
          selected={selectedWeek}
          generating={props.generating}
          onOpen={(week) => {
            setMonth(weekMonth(week) ?? activeMonth);
            props.onSelectWeek(week);
          }}
          batch={props.batches.weekly}
          escapeCloses={viewMode === "weekly"}
        />
      ) : browseMode === "monthly" ? (
        <MonthList
          months={props.months}
          current={currentMonth}
          selected={selectedMonth}
          generating={props.generating}
          onOpen={(m) => {
            setYear(m.slice(0, 4));
            props.onSelectMonth(m);
          }}
          batch={props.batches.monthly}
          escapeCloses={viewMode === "monthly"}
        />
      ) : browseMode === "quarterly" ? (
        <QuarterList
          quarters={props.quarters}
          current={currentQuarter}
          selected={selectedQuarter}
          generating={props.generating}
          onOpen={(q) => {
            setYear(q.slice(0, 4));
            props.onSelectQuarter(q);
          }}
          batch={props.batches.quarterly}
          escapeCloses={viewMode === "quarterly"}
        />
      ) : (
        <ProjectsSection
          projects={props.projects}
          selectedProjectId={props.selectedProjectId}
          onSelectProject={props.onSelectProject}
          onRenameProject={props.onRenameProject}
          onReorderProjects={props.onReorderProjects}
          onSetArchived={props.onSetProjectArchived}
          onQuickCreateProject={props.onQuickCreateProject}
        />
      )}

      <SidebarFooter
        scanning={props.scanning}
        scanStatus={props.scanStatus}
        onScan={props.onScan}
        statsActive={viewMode === "stats"}
        onToggleStats={() => onViewModeChange(viewMode === "stats" ? lastBrowseMode : "stats")}
        searchActive={viewMode === "search"}
        onToggleSearch={() => onViewModeChange(viewMode === "search" ? lastBrowseMode : "search")}
        onOpenSettings={props.onOpenSettings}
      />
    </aside>
  );
}
