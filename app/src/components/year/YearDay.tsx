// The working day: when in the day the year's time fell (a 24-hour ring, the peak hour in its
// centre), the working window and its share, the late-night share, time per weekday, and the
// busiest day, which opens that day.

import { useMemo } from "react";
import { formatMonthDay, useLanguage, weekdayName } from "../../i18n";
import { formatDuration, formatPct } from "../stats/statsFormat";
import { Said, YearCard, type CardProps } from "./YearFrame";
import { ringWedges, sentenceHours, workingWindow } from "./yearLayout";

export function DayCard({ y, onOpenDay, ...place }: CardProps & { onOpenDay: (date: string) => void }) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const wedges = useMemo(() => ringWedges(y.hours), [y.hours]);
  const span = workingWindow(y.hours);
  const maxDay = Math.max(1, ...y.weekdays);
  // 1 January 2024 was a Monday.
  const weekdayLabel = (i: number) => weekdayName(lang, `2024-01-0${i + 1}`);

  return (
    <YearCard {...place} tone="deep" label={ty.day} wide className="year-day">
      <div className="year-day-body">
        <div className="year-ring">
          <svg viewBox="-100 -100 200 200" role="img" aria-label={ty.hoursAria}>
            <circle r="98" className="year-ring-edge" />
            {wedges.map((w) => (
              <path
                key={w.hour}
                d={w.d}
                style={{ fill: `color-mix(in srgb, var(--c-fg) ${Math.round(18 + 77 * w.weight)}%, var(--c-bg))` }}
              >
                <title>{`${ty.hourLabel(w.hour)} · ${formatDuration(y.hours[w.hour])}`}</title>
              </path>
            ))}
            {[0, 6, 12, 18].map((h) => {
              const a = (h / 24) * 2 * Math.PI - Math.PI / 2;
              return (
                <text key={h} x={52 * Math.cos(a)} y={52 * Math.sin(a) + 2.5} className="year-ring-tick">
                  {h}
                </text>
              );
            })}
          </svg>
          {y.peakHour !== null && (
            <div className="year-ring-mid">
              <b>{ty.hourLabel(y.peakHour)}</b>
              <span>{ty.peakHour}</span>
            </div>
          )}
        </div>

        <div className="year-day-facts">
          {span && (
            <p>
              <Said
                template={ty.window}
                values={[ty.hourLabel(span.start), ty.hourLabel(span.end), `${span.pct}%`]}
              />
            </p>
          )}
          <p>
            <Said template={ty.lateNight} values={[formatPct(y.lateNightPct)]} />
          </p>
          <div className="year-week" role="img" aria-label={ty.weekdaysAria}>
            {y.weekdays.map((m, i) => (
              <div key={i} title={`${weekdayLabel(i)} · ${formatDuration(m)}`}>
                <i style={{ height: `${Math.round((m / maxDay) * 72)}px` }} />
                <span>{weekdayLabel(i)}</span>
              </div>
            ))}
          </div>
          {y.busiestDay && (
            <p className="year-day-busiest">
              <Said
                template={ty.busiestDayIs}
                values={[
                  <button
                    key="day"
                    type="button"
                    className="year-link"
                    title={ty.openDay(y.busiestDay.date)}
                    onClick={() => onOpenDay(y.busiestDay!.date)}
                  >
                    {formatMonthDay(lang, y.busiestDay.date)}
                  </button>,
                  ty.hoursPhrase(sentenceHours(y.busiestDay.activeMinutes)),
                ]}
              />
            </p>
          )}
        </div>
      </div>
    </YearCard>
  );
}
