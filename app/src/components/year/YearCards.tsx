// The year in review's cards that show numbers or text: cover, overview, agents and models,
// projects, the narrative placeholders and the closing. The rhythm card is `YearRhythm.tsx`.

import type { ReactNode } from "react";
import { useCountUp } from "../../hooks/useCountUp";
import { formatMonthDay, useLanguage } from "../../i18n";
import type { YearStats } from "../../types";
import { formatInt, formatPct, formatTokens } from "../stats/statsFormat";
import { bigDuration, closingNumbers, sexagenaryName } from "./yearLayout";

export type CardTone = "deep" | "light" | "lightest";

/** One screen of the page: a solid tone, a label, the content and a folio. */
export function YearCard(props: {
  index: number;
  total: number;
  tone: CardTone;
  label?: string;
  seen: boolean;
  className?: string;
  children: ReactNode;
}) {
  const { t } = useLanguage();
  return (
    <section
      className={`year-card year-card--${props.tone} ${props.label ? "has-label" : ""} ${props.seen ? "is-seen" : ""} ${props.className ?? ""}`}
      data-card={props.index}
    >
      <div className="year-card-inner">
        {props.label && <h2 className="year-card-label">{props.label}</h2>}
        {props.children}
      </div>
      <div className="year-folio">{t.year.folio(props.index + 1, props.total)}</div>
    </section>
  );
}

/** A large numeral that counts up once its card is seen. */
function Big({ value, run, unit }: { value: number; run: boolean; unit?: string }) {
  const shown = useCountUp(value, run);
  return (
    <span className="year-big">
      {formatInt(shown)}
      {unit && <span className="year-big-unit">{unit}</span>}
    </span>
  );
}

export function CoverCard({ y, seen, index, total }: CardProps) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  return (
    <YearCard index={index} total={total} tone="deep" seen={seen} className="year-cover">
      <div className="year-cover-head">
        <div className="year-cover-year">{y.year}</div>
        {/* Shown by the Lantai themes only (styles/year.css). */}
        <div className="year-seal" aria-hidden>
          {sexagenaryName(y.year, ty.stems, ty.branches)}
        </div>
      </div>
      <div className="year-cover-title">{ty.coverTitle}</div>
      <div className="year-cover-rule" aria-hidden />
      <div className="year-cover-coverage">
        {y.dataSince && <span>{ty.dataSince(formatMonthDay(lang, y.dataSince))}</span>}
        {y.asOf && <span>{ty.asOf(formatMonthDay(lang, y.asOf))}</span>}
      </div>
    </YearCard>
  );
}

export interface CardProps {
  y: YearStats;
  seen: boolean;
  index: number;
  total: number;
}

export function OverviewCard({ y, seen, index, total }: CardProps) {
  const { t } = useLanguage();
  const ty = t.year;
  const time = bigDuration(y.activeMinutes);
  const figure = (label: string, value: ReactNode, sub?: string) => (
    <div className="year-figure">
      <div className="year-figure-value">{value}</div>
      <div className="year-figure-label">{label}</div>
      {sub && <div className="year-figure-sub">{sub}</div>}
    </div>
  );
  return (
    <YearCard index={index} total={total} tone="deep" label={ty.overview} seen={seen}>
      <div className="year-figures">
        {figure(
          ty.activeTime,
          <Big value={time.value} run={seen} unit={time.unit === "h" ? ty.hoursUnit : ty.minutesUnit} />,
        )}
        {figure(ty.activeDays, <Big value={y.activeDays} run={seen} />)}
        {figure(ty.sessions, <Big value={y.sessions} run={seen} />)}
        {figure(ty.turns, <Big value={y.turns} run={seen} />)}
        {figure(ty.filesChanged, <Big value={y.filesChanged} run={seen} />)}
        {figure(
          ty.lines,
          <span className="year-lines">
            <span>+<Big value={y.linesAdded} run={seen} /></span>
            <span className="year-lines-removed">−<Big value={y.linesRemoved} run={seen} /></span>
          </span>,
        )}
        {figure(
          ty.projects,
          <Big value={y.projectsActive} run={seen} />,
          ty.projectsCreated(y.projectsCreated),
        )}
      </div>
    </YearCard>
  );
}

export function AgentsCard({ y, seen, index, total }: CardProps) {
  const { t } = useLanguage();
  const ty = t.year;
  const tools = y.tools.filter((c) => c.calls > 0);
  return (
    <YearCard index={index} total={total} tone="deep" label={ty.agents} seen={seen}>
      <div className="year-columns">
        <div>
          <h3 className="year-sub-label">{ty.agentsByTime}</h3>
          <ShareList rows={y.agents.map((a) => ({ key: a.agent, label: a.name, pct: a.sharePct }))} />
        </div>
        <div>
          <h3 className="year-sub-label">{ty.waysOfWorking}</h3>
          <ShareList
            rows={tools.map((c) => ({
              key: c.key,
              label: t.stats.tools[c.key] ?? c.label,
              pct: c.sharePct,
            }))}
          />
        </div>
      </div>
      <div className="year-token-row">
        <div className="year-figure">
          <div className="year-figure-value">
            <span className="year-big">{formatTokens(y.tokens.usage.totalTokens)}</span>
          </div>
          <div className="year-figure-label">{ty.tokens}</div>
        </div>
        <div className="year-figure">
          <div className="year-figure-value">
            <span className="year-big">{formatPct(y.tokens.cacheHitPct)}</span>
          </div>
          <div className="year-figure-label">{ty.cacheHit}</div>
        </div>
        <div className="year-figure">
          <div className="year-figure-value">
            <Big value={y.modelsUsed} run={seen} />
          </div>
          <div className="year-figure-label">{ty.models}</div>
        </div>
      </div>
    </YearCard>
  );
}

function ShareList({ rows }: { rows: { key: string; label: string; pct: number }[] }) {
  return (
    <ul className="year-share-list">
      {rows.map((r) => (
        <li key={r.key}>
          <span className="year-share-name">{r.label}</span>
          <span className="year-share-bar" aria-hidden>
            <span style={{ width: `${Math.max(1, r.pct)}%` }} />
          </span>
          <span className="year-share-pct">{formatPct(r.pct)}</span>
        </li>
      ))}
    </ul>
  );
}

/** How many projects the projects card lists before summing up the rest. */
const PROJECT_ROWS = 8;

/** Until the narrative exists, each project's numbers stand in for the project cards. */
export function ProjectsCard({ y, seen, index, total }: CardProps) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const shown = y.projects.slice(0, PROJECT_ROWS);
  const rest = y.projects.slice(PROJECT_ROWS);
  const restMinutes = rest.reduce((sum, p) => sum + p.activeMinutes, 0);
  const hours = (m: number) => `${Math.round(m / 60)} ${ty.hoursUnit}`;
  return (
    <YearCard index={index} total={total} tone="light" label={ty.projectsTitle} seen={seen}>
      <ol className="year-projects">
        {shown.map((p) => (
          <li key={p.projectId}>
            <span className="year-project-name">{p.name}</span>
            <span className="year-project-time">{hours(p.activeMinutes)}</span>
            <span className="year-project-meta">
              {ty.projectMeta(p.activeDays, formatPct(p.sharePct))}
            </span>
            <span className="year-project-months" aria-label={ty.monthsActive}>
              {Array.from({ length: 12 }, (_, i) => (
                <span
                  key={i}
                  className={p.months.includes(i + 1) ? "on" : ""}
                  title={new Intl.DateTimeFormat(lang, { month: "long" }).format(new Date(2024, i, 1))}
                />
              ))}
            </span>
          </li>
        ))}
      </ol>
      {rest.length > 0 && <p className="year-muted">{ty.moreProjects(rest.length, hours(restMinutes))}</p>}
      <p className="year-placeholder-note">{ty.projectsNote}</p>
    </YearCard>
  );
}

/** A narrative card before the narrative is generated: what it will hold. */
export function PlaceholderCard(props: {
  index: number;
  total: number;
  seen: boolean;
  tone: CardTone;
  label: string;
  hint: string;
}) {
  const { t } = useLanguage();
  return (
    <YearCard
      index={props.index}
      total={props.total}
      tone={props.tone}
      label={props.label}
      seen={props.seen}
      className="year-placeholder"
    >
      <p className="year-placeholder-hint">{props.hint}</p>
      <p className="year-placeholder-note">{t.year.notGenerated}</p>
    </YearCard>
  );
}

/** On the last card: back to the cover. */
export function BackToStart({ onClick }: { onClick: () => void }) {
  const ty = useLanguage().t.year;
  return (
    <button type="button" className="btn btn-ghost btn-xs year-back-to-start" onClick={onClick}>
      ↑ {ty.backToStart}
    </button>
  );
}

export function ClosingCard({
  y,
  seen,
  index,
  total,
  onBackToStart,
}: CardProps & { onBackToStart: () => void }) {
  const { t } = useLanguage();
  return (
    <YearCard index={index} total={total} tone="lightest" seen={seen} className="year-closing">
      <div className="year-closing-mark" aria-hidden />
      <p className="year-closing-text">{t.year.closingSentence(closingNumbers(y))}</p>
      <BackToStart onClick={onBackToStart} />
    </YearCard>
  );
}
