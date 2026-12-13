// Sidebar calendar: a day heatmap (daily view), the same month as ISO-week rows (weekly
// view), a 4x3 month heatmap of one year (monthly view), or that year as quarter rows of three
// months (quarterly view). The shown month and year are
// owned by the sidebar so its lists can move the calendar too.

import { useMemo } from "react";
import { monthName, useLanguage, weekdayInitials } from "../../i18n";
import type { DayOverview, MonthOverview, QuarterOverview, WeekOverview } from "../../types";
import {
  activityLevel,
  isoWeekKey,
  monthCells,
  shiftMonth,
  shiftYear,
  weekMonth,
} from "../../dates";
import { useSwipeStep } from "./useSwipeStep";
import { TargetIcon, YearIcon } from "../icons";

export type CalendarMode = "daily" | "weekly" | "monthly" | "quarterly";

interface SidebarCalendarProps {
  mode: CalendarMode;
  /** Shown month ("YYYY-MM") in day and week modes. */
  month: string;
  setMonth: (update: (prev: string) => string) => void;
  /** Shown year ("YYYY") in month and quarter modes. */
  year: string;
  setYear: (update: (prev: string) => string) => void;
  today: string;
  days: DayOverview[];
  selectedDate: string;
  onSelectDate: (date: string) => void;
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
  /** Open the year in review of the shown year (offered in month mode). */
  onOpenYear: (year: number) => void;
}

/** Overviews keyed by period, plus the largest active time for the heat scale. */
function useHeat<T extends { activeMinutes: number }>(items: T[], key: (t: T) => string) {
  return useMemo(() => {
    const map = new Map<string, T>();
    for (const it of items) map.set(key(it), it);
    return { map, max: Math.max(60, ...items.map((it) => it.activeMinutes)) };
    // `key` is a constant accessor at each call site, so only `items` matters.
  }, [items]);
}

export function SidebarCalendar(props: SidebarCalendarProps) {
  const { mode, month, setMonth, year, setYear, today } = props;
  const { lang, t } = useLanguage();
  const tc = t.calendar;
  const weekdays = useMemo(() => weekdayInitials(lang), [lang]);
  // Month and quarter modes show a year; the others a month.
  const monthMode = mode === "monthly" || mode === "quarterly";
  const step = (delta: 1 | -1) =>
    monthMode ? setYear((y) => shiftYear(y, delta)) : setMonth((m) => shiftMonth(m, delta));
  const swipe = useSwipeStep(step);

  const dayHeat = useHeat(props.days, (d) => d.localDate);
  const weekHeat = useHeat(props.weeks, (w) => w.week);
  const monthHeat = useHeat(props.months, (m) => m.month);
  const quarterHeat = useHeat(props.quarters, (q) => q.quarter);
  const cells = useMemo(() => monthCells(month), [month]);
  const todayMonth = today.slice(0, 7);
  const dayLevel = (date: string) =>
    activityLevel(dayHeat.map.get(date)?.activeMinutes ?? 0, dayHeat.max);

  const dayGrid = (
    <div className="calendar-grid">
      {weekdays.map((w, i) => (
        <div key={i} className="calendar-weekday">
          {w}
        </div>
      ))}
      {cells.map((cell) => {
        const info = dayHeat.map.get(cell.date);
        const classes = [
          "calendar-day",
          `level-${dayLevel(cell.date)}`,
          cell.inMonth ? "" : "outside-month",
          cell.date === props.selectedDate ? "selected" : "",
          cell.date === today ? "today" : "",
        ];
        return (
          <button
            key={cell.date}
            type="button"
            className={classes.join(" ")}
            title={
              info
                ? tc.daySummary(
                    cell.date,
                    info.slices,
                    info.activeMinutes,
                    info.unassignedSlices,
                  )
                : cell.date
            }
            onClick={() => props.onSelectDate(cell.date)}
          >
            <span>{cell.day}</span>
          </button>
        );
      })}
    </div>
  );

  // One row per ISO week with its number; dates are muted and the selected week is framed.
  const weekRows = Array.from({ length: cells.length / 7 }, (_, i) => cells.slice(i * 7, i * 7 + 7));
  const weekGrid = (
    <div className="calendar-week-grid">
      <div className="calendar-week-row header">
        <span className="calendar-weekday">{tc.week}</span>
        {weekdays.map((w, i) => (
          <span key={i} className="calendar-weekday">
            {w}
          </span>
        ))}
      </div>
      {weekRows.map((row) => {
        const key = isoWeekKey(row[0].date);
        const info = weekHeat.map.get(key);
        const level = activityLevel(info?.activeMinutes ?? 0, weekHeat.max);
        return (
          <button
            key={key}
            type="button"
            className={`calendar-week-row ${key === props.selectedWeek ? "selected" : ""} ${
              key === props.currentWeek ? "current" : ""
            }`}
            title={
              info
                ? tc.weekSummary(
                    key,
                    info.activeDays,
                    info.slices,
                    info.activeMinutes,
                    info.reportStatus,
                  )
                : key
            }
            onClick={() => props.onSelectWeek(key)}
          >
            <span className={`calendar-week-num level-${level}`}>W{key.slice(6)}</span>
            {row.map((cell) => (
              <span
                key={cell.date}
                className={`calendar-day level-${dayLevel(cell.date)} ${
                  cell.inMonth ? "" : "outside-month"
                }`}
              >
                {cell.day}
              </span>
            ))}
          </button>
        );
      })}
    </div>
  );

  const monthGrid = (
    <div className="calendar-month-grid">
      {Array.from({ length: 12 }, (_, idx) => {
        const label = monthName(lang, idx);
        const key = `${year}-${String(idx + 1).padStart(2, "0")}`;
        const info = monthHeat.map.get(key);
        const level = activityLevel(info?.activeMinutes ?? 0, monthHeat.max);
        return (
          <button
            key={key}
            type="button"
            className={`calendar-day calendar-month-cell level-${level} ${
              key === props.selectedMonth ? "selected" : ""
            } ${key === props.currentMonth ? "today" : ""}`}
            title={
              info
                ? tc.monthSummary(
                    key,
                    info.reportedWeeks,
                    info.activeWeeks,
                    info.slices,
                    info.activeMinutes,
                  )
                : key
            }
            onClick={() => props.onSelectMonth(key)}
          >
            <span>{label}</span>
          </button>
        );
      })}
    </div>
  );

  // One row per quarter: its label shaded by the quarter's activity, then its three months
  // shaded by theirs (muted, as dates are in week rows); the selected quarter is framed.
  const quarterGrid = (
    <div className="calendar-week-grid">
      {[1, 2, 3, 4].map((n) => {
        const key = `${year}-Q${n}`;
        const info = quarterHeat.map.get(key);
        const level = activityLevel(info?.activeMinutes ?? 0, quarterHeat.max);
        return (
          <button
            key={key}
            type="button"
            className={`calendar-week-row calendar-quarter-row ${
              key === props.selectedQuarter ? "selected" : ""
            } ${key === props.currentQuarter ? "current" : ""}`}
            title={
              info
                ? tc.quarterSummary(
                    key,
                    info.reportedMonths,
                    info.activeMonths,
                    info.slices,
                    info.activeMinutes,
                  )
                : key
            }
            onClick={() => props.onSelectQuarter(key)}
          >
            <span className={`calendar-week-num level-${level}`}>Q{n}</span>
            {[0, 1, 2].map((i) => {
              const idx = (n - 1) * 3 + i;
              const month = `${year}-${String(idx + 1).padStart(2, "0")}`;
              const minutes = monthHeat.map.get(month)?.activeMinutes ?? 0;
              return (
                <span
                  key={month}
                  className={`calendar-day level-${activityLevel(minutes, monthHeat.max)}`}
                >
                  {monthName(lang, idx)}
                </span>
              );
            })}
          </button>
        );
      })}
    </div>
  );

  // "Jump to the current period" button, per mode.
  const jump =
    mode === "quarterly"
      ? {
          label: tc.thisQuarter,
          title: props.currentQuarter
            ? tc.jumpTo(tc.thisQuarter, props.currentQuarter)
            : tc.thisQuarter,
          current: props.currentQuarter,
          disabled:
            !props.currentQuarter ||
            (props.selectedQuarter === props.currentQuarter &&
              year === props.currentQuarter.slice(0, 4)),
          go: () => {
            setYear(() => props.currentQuarter.slice(0, 4));
            props.onSelectQuarter(props.currentQuarter);
          },
        }
      : mode === "monthly"
      ? {
          label: tc.thisMonth,
          title: props.currentMonth ? tc.jumpTo(tc.thisMonth, props.currentMonth) : tc.thisMonth,
          current: props.currentMonth,
          disabled:
            !props.currentMonth ||
            (props.selectedMonth === props.currentMonth &&
              year === props.currentMonth.slice(0, 4)),
          go: () => {
            setYear(() => props.currentMonth.slice(0, 4));
            props.onSelectMonth(props.currentMonth);
          },
        }
      : mode === "weekly"
        ? {
            label: tc.thisWeek,
            title: props.currentWeek ? tc.jumpTo(tc.thisWeek, props.currentWeek) : tc.thisWeek,
            current: props.currentWeek,
            disabled:
              !props.currentWeek ||
              (props.selectedWeek === props.currentWeek &&
                month === weekMonth(props.currentWeek)),
            go: () => {
              setMonth(() => weekMonth(props.currentWeek) ?? todayMonth);
              props.onSelectWeek(props.currentWeek);
            },
          }
        : {
            label: tc.today,
            title: today ? tc.jumpTo(tc.today, today) : tc.jumpToToday,
            current: today,
            disabled: !today || (props.selectedDate === today && month === todayMonth),
            go: () => {
              setMonth(() => todayMonth);
              props.onSelectDate(today);
            },
          };

  const prevLabel = monthMode ? tc.previousYear : tc.previousMonth;
  const nextLabel = monthMode ? tc.nextYear : tc.nextMonth;
  return (
    <div
      className="sidebar-section calendar-swipe-area"
      onWheel={swipe.onWheel}
      onTouchStart={swipe.onTouchStart}
      onTouchEnd={swipe.onTouchEnd}
    >
      <div className="calendar-header">
        <span className="calendar-month">{monthMode ? year : month}</span>
        <div className="calendar-nav">
          {mode === "monthly" && (
            <button
              type="button"
              className="btn-icon calendar-year-btn"
              onClick={() => props.onOpenYear(Number(year))}
              aria-label={t.year.open(Number(year))}
              data-tip={t.year.open(Number(year))}
            >
              <YearIcon />
            </button>
          )}
          <button
            type="button"
            className="btn-icon"
            onClick={() => step(-1)}
            title={prevLabel}
            aria-label={prevLabel}
          >
            &lt;
          </button>
          <button
            type="button"
            className="btn-icon calendar-today-btn"
            disabled={jump.disabled}
            onClick={() => {
              if (jump.current) jump.go();
            }}
            aria-label={jump.title}
            data-tip={jump.title}
          >
            <TargetIcon />
          </button>
          <button
            type="button"
            className="btn-icon"
            onClick={() => step(1)}
            title={nextLabel}
            aria-label={nextLabel}
          >
            &gt;
          </button>
        </div>
      </div>
      {mode === "quarterly"
        ? quarterGrid
        : mode === "monthly"
          ? monthGrid
          : mode === "weekly"
            ? weekGrid
            : dayGrid}
    </div>
  );
}
