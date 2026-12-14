// The year's months and its chapters: each month's active time stacked by project (the top four
// and the rest) across the whole width, its hours on top, with a legend. With a narrative, the
// chapters run as a band over their months, their sentences below; without one, the busiest
// month and how many months had activity lead the card. Months before the data starts are an
// outline; an active month without a monthly report is marked under its bar.

import { ProjectName } from "../project/Directory";
import { monthName, useLanguage } from "../../i18n";
import type { MonthAnchor, YearChapter } from "../../types";
import { formatDuration } from "../stats/statsFormat";
import { Said, YearCard, type CardProps } from "./YearFrame";
import { busiestMonth, chapterShade, citedProjects, sentenceHours } from "./yearLayout";

const SERIES = ["var(--series-1)", "var(--series-2)", "var(--series-3)", "var(--series-4)"];

export function MonthsCard({
  y,
  unreported,
  chapters,
  projectNames,
  onOpen,
  ...place
}: CardProps & {
  unreported: string[];
  chapters: YearChapter[];
  projectNames: Map<number, string>;
  onOpen: (anchor: MonthAnchor) => void;
}) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const max = Math.max(60, ...y.months.map((m) => m.activeMinutes));
  const firstMonth = y.dataSince ? Number(y.dataSince.slice(5, 7)) : 1;
  const key = (month: number) => `${y.year}-${String(month).padStart(2, "0")}`;
  const peak = busiestMonth(y.months);
  const activeMonths = y.months.filter((m) => m.activeMinutes > 0).length;
  const shade = (i: number) =>
    `color-mix(in srgb, var(--accent) ${chapterShade(i, chapters.length)}%, var(--text))`;
  const span = (c: YearChapter) =>
    c.from === c.to
      ? monthName(lang, c.from - 1)
      : `${monthName(lang, c.from - 1)}–${monthName(lang, c.to - 1)}`;

  return (
    <YearCard
      {...place}
      tone="light"
      label={chapters.length > 0 ? ty.chapters : ty.months}
      wide
      className={`year-months-card ${chapters.length > 0 ? "has-chapters" : ""}`}
    >
      {chapters.length > 0 && (
        <div className="year-chapter-band">
          {chapters.map((c, i) => {
            const first = c.anchors[0];
            return (
              <button
                key={i}
                type="button"
                className="year-chapter"
                style={{ gridColumn: `${c.from} / ${c.to + 1}`, background: shade(i) }}
                disabled={!first}
                title={first ? ty.openMonth(first.month) : undefined}
                onClick={() => first && onOpen(first)}
              >
                <small>
                  {ty.chapterNumber(i + 1)} · {span(c)}
                </small>
                <b>{c.name}</b>
              </button>
            );
          })}
        </div>
      )}
      {chapters.length === 0 && peak && (
        <p className="year-months-lead">
          <span>
            <Said
              template={ty.busiestMonthIs}
              values={[monthName(lang, peak.month - 1), sentenceHours(peak.activeMinutes)]}
            />
          </span>
          <span>
            <Said template={ty.activeMonths} values={[activeMonths]} />
          </span>
        </p>
      )}
      <div className="year-months" role="img" aria-label={ty.monthsAria}>
        {y.months.map((m) => {
          const before = m.month < firstMonth;
          const missing = unreported.includes(key(m.month));
          return (
            <div key={m.month} className={`year-month ${before ? "before" : ""}`}>
              <div className="year-month-bar" title={before ? ty.beforeData : formatDuration(m.activeMinutes)}>
                {!before &&
                  m.topMinutes.map((mins, i) =>
                    mins > 0 ? (
                      <i key={i} style={{ height: `${(mins / max) * 100}%`, background: SERIES[i] }} />
                    ) : null,
                  )}
                {!before && m.otherMinutes > 0 && (
                  <i style={{ height: `${(m.otherMinutes / max) * 100}%`, background: "var(--series-other)" }} />
                )}
                {m.activeMinutes > 0 && (
                  <span className={`year-month-hours ${m.month === peak?.month ? "is-peak" : ""}`}>
                    {sentenceHours(m.activeMinutes)}
                  </span>
                )}
              </div>
              <div className="year-month-label">
                {monthName(lang, m.month - 1)}
                {missing && (
                  <span className="year-month-missing" title={ty.noMonthlyReport} aria-label={ty.noMonthlyReport} />
                )}
              </div>
            </div>
          );
        })}
      </div>
      {y.topProjects.length > 0 && (
        <ul className="year-legend">
          {y.topProjects.map((p, i) => (
            <li key={p.projectId}>
              <span style={{ background: SERIES[i] }} />
              <ProjectName name={p.name} />
            </li>
          ))}
          <li>
            <span style={{ background: "var(--series-other)" }} />
            {ty.other}
          </li>
          {unreported.length > 0 && (
            <li className="year-legend-missing">
              <span className="year-month-missing" />
              {ty.noMonthlyReport}
            </li>
          )}
        </ul>
      )}
      {chapters.length > 0 && (
        <ol className="year-chapter-texts" style={{ gridTemplateColumns: `repeat(${chapters.length}, 1fr)` }}>
          {chapters.map((c, i) => {
            const cited = citedProjects(c.anchors, projectNames);
            return (
              <li key={i} style={{ borderTopColor: shade(i) }}>
                <span className="year-chapter-tag">
                  {ty.chapterNumber(i + 1)} · {c.name}
                </span>
                <p>{c.text}</p>
                {cited.length > 0 && <span className="year-cited">{cited.join(" · ")}</span>}
              </li>
            );
          })}
        </ol>
      )}
    </YearCard>
  );
}
