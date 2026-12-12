// The year's rhythm card: the heat map of the year, the longest run, the busiest day (which
// opens that day) and month, and the months stacked by project.

import { useMemo } from "react";
import { formatMonthDay, monthName, useLanguage } from "../../i18n";
import { formatDuration } from "../stats/statsFormat";
import { YearCard, type CardProps } from "./YearCards";
import { busiestMonth, heatColumns, monthStarts } from "./yearLayout";

const SERIES = ["var(--series-1)", "var(--series-2)", "var(--series-3)", "var(--series-4)"];

export function RhythmCard({
  y,
  seen,
  index,
  total,
  onOpenDay,
}: CardProps & { onOpenDay: (date: string) => void }) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const columns = useMemo(() => heatColumns(y.year, y.days, y.dataSince), [y]);
  const starts = useMemo(() => monthStarts(columns), [columns]);
  const peakMonth = busiestMonth(y.months);
  const maxMonth = Math.max(60, ...y.months.map((m) => m.activeMinutes));
  const busiest = y.busiestDay?.date;

  return (
    <YearCard index={index} total={total} tone="deep" label={ty.rhythm} seen={seen}>
      <div className="year-heat" role="img" aria-label={ty.heatAria}>
        <div
          className="year-heat-months"
          style={{ gridTemplateColumns: `repeat(${columns.length}, 1fr)` }}
        >
          {starts.map((s) => (
            <span key={s.month} style={{ gridColumn: s.column + 1 }}>
              {monthName(lang, s.month - 1)}
            </span>
          ))}
        </div>
        <div
          className="year-heat-grid"
          style={{ gridTemplateColumns: `repeat(${columns.length}, 1fr)` }}
        >
          {columns.map((col, ci) =>
            col.map((c, ri) => (
              <span
                key={c.date}
                style={{ gridColumn: ci + 1, gridRow: ri + 1 }}
                className={[
                  "year-heat-cell",
                  c.outsideYear ? "outside" : c.beforeData ? "before" : `level-${c.level}`,
                  c.date === busiest ? "busiest" : "",
                ].join(" ")}
                title={
                  c.outsideYear
                    ? undefined
                    : c.beforeData
                      ? `${c.date} · ${ty.beforeData}`
                      : `${c.date} · ${formatDuration(c.minutes)}`
                }
              />
            )),
          )}
        </div>
      </div>

      <div className="year-rhythm-facts">
        {y.longestRun && (
          <div className="year-fact">
            <div className="year-fact-label">{ty.longestRun}</div>
            <div className="year-fact-value">{ty.days(y.longestRun.days)}</div>
            <div className="year-fact-sub">
              {formatMonthDay(lang, y.longestRun.start)} – {formatMonthDay(lang, y.longestRun.end)}
            </div>
          </div>
        )}
        {y.busiestDay && (
          <div className="year-fact">
            <div className="year-fact-label">{ty.busiestDay}</div>
            <button
              type="button"
              className="year-fact-value year-link"
              onClick={() => onOpenDay(y.busiestDay!.date)}
              title={ty.openDay(y.busiestDay.date)}
            >
              {formatMonthDay(lang, y.busiestDay.date)}
            </button>
            <div className="year-fact-sub">{formatDuration(y.busiestDay.activeMinutes)}</div>
          </div>
        )}
        {peakMonth && (
          <div className="year-fact">
            <div className="year-fact-label">{ty.busiestMonth}</div>
            <div className="year-fact-value">
              {new Intl.DateTimeFormat(lang, { month: "long" }).format(
                new Date(2024, peakMonth.month - 1, 1),
              )}
            </div>
            <div className="year-fact-sub">{formatDuration(peakMonth.activeMinutes)}</div>
          </div>
        )}
      </div>

      <div className="year-months" role="img" aria-label={ty.monthsAria}>
        {y.months.map((m) => (
          <div key={m.month} className="year-month">
            <div className="year-month-bar" title={formatDuration(m.activeMinutes)}>
              {m.topMinutes.map((mins, i) =>
                mins > 0 ? (
                  <span
                    key={i}
                    style={{ height: `${(mins / maxMonth) * 100}%`, background: SERIES[i] }}
                  />
                ) : null,
              )}
              {m.otherMinutes > 0 && (
                <span
                  style={{
                    height: `${(m.otherMinutes / maxMonth) * 100}%`,
                    background: "var(--series-other)",
                  }}
                />
              )}
            </div>
            <div className="year-month-label">{monthName(lang, m.month - 1)}</div>
          </div>
        ))}
      </div>
      {y.topProjects.length > 0 && (
        <ul className="year-legend">
          {y.topProjects.map((p, i) => (
            <li key={p.projectId}>
              <span style={{ background: SERIES[i] }} />
              {p.name}
            </li>
          ))}
          <li>
            <span style={{ background: "var(--series-other)" }} />
            {ty.other}
          </li>
        </ul>
      )}
    </YearCard>
  );
}
