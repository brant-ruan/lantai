// The year in review's cover: the year in very large numerals, the narrative's headline beside
// it, the coverage, and the whole year's heat map across the foot as the cover's picture (the
// busiest day ringed and opening that day).

import { useMemo } from "react";
import { formatMonthDay, monthName, useLanguage } from "../../i18n";
import { formatDuration } from "../stats/statsFormat";
import { YearCard, type CardProps } from "./YearFrame";
import { heatColumns, monthStarts, sexagenaryName } from "./yearLayout";

export function CoverCard({
  y,
  headline,
  onOpenDay,
  ...place
}: CardProps & { headline: string | null; onOpenDay: (date: string) => void }) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const columns = useMemo(() => heatColumns(y.year, y.days, y.dataSince), [y]);
  const starts = useMemo(() => monthStarts(columns), [columns]);
  const busiest = y.busiestDay?.date;
  const grid = { gridTemplateColumns: `repeat(${columns.length}, 1fr)` };

  return (
    <YearCard {...place} tone="deep" label={ty.title} wide className="year-cover">
      <div className="year-cover-top">
        <div className="year-cover-mast">
          <div className="year-cover-year">{y.year}</div>
          <div className="year-cover-title">{ty.coverTitle}</div>
        </div>
        <div className="year-cover-side">
          {/* Shown by the Lantai themes only (styles/year.css). */}
          <div className="year-seal" aria-hidden>
            {sexagenaryName(y.year, ty.stems, ty.branches)}
          </div>
          {headline && <p className="year-cover-headline">{headline}</p>}
          <div className="year-cover-coverage">
            {y.dataSince && <span>{ty.dataSince(formatMonthDay(lang, y.dataSince))}</span>}
            {y.asOf && <span>{ty.asOf(formatMonthDay(lang, y.asOf))}</span>}
            <span>{ty.activeDaysCount(y.activeDays)}</span>
          </div>
        </div>
      </div>

      <div className="year-print" role="img" aria-label={ty.heatAria}>
        <div className="year-print-grid" style={grid}>
          {columns.map((col, ci) =>
            col.map((c, ri) => {
              const place = { gridColumn: ci + 1, gridRow: ri + 1 };
              const cls = [
                "year-print-cell",
                c.outsideYear ? "outside" : c.beforeData ? "before" : `level-${c.level}`,
              ].join(" ");
              if (c.date === busiest && y.busiestDay) {
                return (
                  <button
                    key={c.date}
                    type="button"
                    style={place}
                    className={`${cls} busiest`}
                    title={`${ty.busiestDay} · ${formatMonthDay(lang, c.date)} · ${formatDuration(c.minutes)}`}
                    aria-label={ty.openDay(c.date)}
                    onClick={() => onOpenDay(c.date)}
                  />
                );
              }
              return (
                <span
                  key={c.date}
                  style={place}
                  className={cls}
                  title={
                    c.outsideYear
                      ? undefined
                      : c.beforeData
                        ? `${c.date} · ${ty.beforeData}`
                        : `${c.date} · ${formatDuration(c.minutes)}`
                  }
                />
              );
            }),
          )}
        </div>
        <div className="year-print-months" style={grid}>
          {starts.map((s) => (
            <span key={s.month} style={{ gridColumn: s.column + 1 }}>
              {monthName(lang, s.month - 1)}
            </span>
          ))}
        </div>
      </div>
    </YearCard>
  );
}
