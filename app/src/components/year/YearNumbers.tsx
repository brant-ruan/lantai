// The year in review's number cards that need no model: the weight of the year (its hours as
// one figure, then in words, and lines written against lines deleted), agents and models, and
// every project's numbers (until the narrative gives key projects their own cards). The cover
// is `YearCover.tsx`, the day `YearDay.tsx`, the months `YearMonths.tsx`, the colophon
// `YearColophon.tsx`.

import { ProjectName } from "../project/Directory";
import { useLanguage } from "../../i18n";
import { formatInt, formatPct, formatTokens } from "../stats/statsFormat";
import { Big, Said, YearCard, type CardProps } from "./YearFrame";
import { bandShade, bigDuration, foldSmall, weightFigures } from "./yearLayout";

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

/** Agents and models: the year's tokens as one figure, the agents as one band by active time and
 *  the ways of working as columns by share of tool calls. */
export function AgentsCard({ y, ...place }: CardProps) {
  const { t } = useLanguage();
  const ty = t.year;
  const agents = foldSmall(
    y.agents.map((a) => ({ key: a.agent, label: a.name, pct: a.sharePct })),
    5,
    ty.otherAgents,
  );
  const tools = y.tools
    .filter((c) => c.calls > 0)
    .map((c) => ({ key: c.key, label: t.stats.tools[c.key] ?? c.label, pct: c.sharePct }));
  const maxTool = Math.max(1, ...tools.map((r) => r.pct));
  // A sliver has no room for its share and name; they go on one line under the band.
  const slivers = agents.filter((r) => r.pct < 5);
  const shade = (i: number) =>
    `color-mix(in srgb, var(--c-fg) ${bandShade(i, agents.length)}%, var(--c-bg))`;
  return (
    <YearCard {...place} tone="deep" label={ty.agents} wide className="year-agents">
      <div className="year-weight-top">
        <div className="year-weight-hero">
          <b>{formatTokens(y.tokens.usage.totalTokens)}</b>
          <span>{ty.tokensWord}</span>
        </div>
        <div className="year-weight-says">
          <p>
            <Said template={ty.agentsCache} values={[formatPct(y.tokens.cacheHitPct)]} />
          </p>
          <p>
            <Said
              template={ty.agentsModels(y.modelsUsed, y.agents.length)}
              values={[formatInt(y.modelsUsed), formatInt(y.agents.length)]}
            />
          </p>
        </div>
      </div>
      {agents.length > 0 && (
        <div className="year-agent-band">
          <h3 className="year-sub-label">{ty.agentsByTime}</h3>
          <div className="year-agent-row">
            {agents.map((r, i) => (
              <div key={r.key} style={{ flexGrow: Math.max(r.pct, 0.5) }} title={`${r.label} ${formatPct(r.pct)}`}>
                <i style={{ background: shade(i) }} />
                {r.pct >= 5 && (
                  <>
                    <b>{formatPct(r.pct)}</b>
                    <span>{r.label}</span>
                  </>
                )}
              </div>
            ))}
          </div>
          {slivers.length > 0 && (
            <p className="year-agent-slivers">
              {slivers.map((r) => `${r.label} ${formatPct(r.pct)}`).join(" · ")}
            </p>
          )}
        </div>
      )}
      {tools.length > 0 && (
        <div className="year-ways">
          <h3 className="year-sub-label">{ty.waysOfWorking}</h3>
          <div className="year-ways-cols" style={{ gridTemplateColumns: `repeat(${tools.length}, 1fr)` }}>
            {tools.map((r) => (
              <div key={r.key}>
                <span className="year-ways-pct">{formatPct(r.pct)}</span>
                <span className="year-ways-bar">
                  <i style={{ height: `${Math.max(2, (r.pct / maxTool) * 100)}%` }} />
                </span>
                <span className="year-ways-name">{r.label}</span>
              </div>
            ))}
          </div>
        </div>
      )}
    </YearCard>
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
            <span className="year-project-name">
              <ProjectName name={p.name} />
            </span>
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
      {rest.length > 0 && (
        <p className="year-muted">{ty.moreProjects(rest.length, hours(restMinutes))}</p>
      )}
      <p className="year-placeholder-note">{ty.projectsNote}</p>
    </YearCard>
  );
}
