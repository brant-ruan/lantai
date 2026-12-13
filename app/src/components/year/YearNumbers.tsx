// The year in review's number cards that need no model: the weight of the year (its hours as
// one figure, then in words, and lines written against lines deleted), agents and models, every
// project's numbers (until the narrative gives key projects their own cards) and the closing
// sentence without a narrative. The cover is `YearCover.tsx`, the day `YearDay.tsx`, the months
// `YearMonths.tsx`.

import { useLanguage } from "../../i18n";
import { formatInt, formatPct, formatTokens } from "../stats/statsFormat";
import { BackToStart, Big, Said, YearCard, type CardProps } from "./YearFrame";
import { bigDuration, closingNumbers, weightFigures } from "./yearLayout";

export function WeightCard({ y, ...place }: CardProps) {
  const ty = useLanguage().t.year;
  const time = bigDuration(y.activeMinutes);
  const { workdays, perDay } = weightFigures(y);
  const net = y.linesAdded - y.linesRemoved;
  const lines = y.linesAdded + y.linesRemoved;
  return (
    <YearCard {...place} tone="deep" label={ty.weight} wide className="year-weight">
      <div className="year-weight-top">
        <div className="year-weight-hero">
          <b>
            <Big value={time.value} run={place.seen} />
          </b>
          <span>{time.unit === "h" ? ty.hoursWord : ty.minutesWord}</span>
        </div>
        <div className="year-weight-says">
          <p>
            <Said template={ty.weightDays} values={[formatInt(workdays), formatInt(y.activeDays)]} />
          </p>
          <p>
            {y.longestRun ? (
              <Said template={ty.weightPace} values={[perDay.toFixed(1), formatInt(y.longestRun.days)]} />
            ) : (
              <Said template={ty.weightPaceAlone} values={[perDay.toFixed(1)]} />
            )}
          </p>
          <p>
            <Said
              template={ty.weightWork}
              values={[formatInt(y.sessions), formatInt(y.turns), formatInt(y.projectsActive)]}
            />
          </p>
        </div>
      </div>
      {lines > 0 && (
        <div className="year-balance" role="img" aria-label={ty.linesAria(y.linesAdded, y.linesRemoved)}>
          <div className="year-balance-bar">
            <i style={{ flexGrow: y.linesAdded }} />
            <i className="removed" style={{ flexGrow: y.linesRemoved }} />
          </div>
          <div className="year-balance-legend">
            <span>
              <b>+{formatInt(y.linesAdded)}</b>
              {ty.linesWritten}
            </span>
            <span className="year-balance-net">
              {ty.linesNet(`${net >= 0 ? "+" : "−"}${formatInt(Math.abs(net))}`, formatInt(y.filesChanged))}
            </span>
            <span>
              <b>−{formatInt(y.linesRemoved)}</b>
              {ty.linesDeleted}
            </span>
          </div>
        </div>
      )}
    </YearCard>
  );
}

export function AgentsCard({ y, ...place }: CardProps) {
  const { t } = useLanguage();
  const ty = t.year;
  const tools = y.tools.filter((c) => c.calls > 0);
  return (
    <YearCard {...place} tone="deep" label={ty.agents}>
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
          <div className="year-big">{formatTokens(y.tokens.usage.totalTokens)}</div>
          <div className="year-figure-label">{ty.tokens}</div>
        </div>
        <div className="year-figure">
          <div className="year-big">{formatPct(y.tokens.cacheHitPct)}</div>
          <div className="year-figure-label">{ty.cacheHit}</div>
        </div>
        <div className="year-figure">
          <div className="year-big">
            <Big value={y.modelsUsed} run={place.seen} />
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
export function ProjectsCard({ y, ...place }: CardProps) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const shown = y.projects.slice(0, PROJECT_ROWS);
  const rest = y.projects.slice(PROJECT_ROWS);
  const restMinutes = rest.reduce((sum, p) => sum + p.activeMinutes, 0);
  const hours = (m: number) => `${Math.round(m / 60)} ${ty.hoursUnit}`;
  return (
    <YearCard {...place} tone="light" label={ty.projectsTitle}>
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

export function ClosingCard({ y, onBackToStart, ...place }: CardProps & { onBackToStart: () => void }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="lightest" label={ty.closing} className="year-closing">
      <div className="year-closing-mark" aria-hidden />
      <p className="year-closing-text">{ty.closingSentence(closingNumbers(y))}</p>
      <BackToStart onClick={onBackToStart} />
    </YearCard>
  );
}
