// The year in review's narrative cards: the front page (the lead achievement as a headline,
// the others in columns), one portrait per key project and the other projects as an index. The chapters are drawn on the months card (`YearMonths.tsx`),
// the closing and motto on the colophon (`YearColophon.tsx`).
// Each item's time opens the monthly report it cites at its project.

import { ProjectName } from "../project/Directory";
import { monthName, useLanguage } from "../../i18n";
import type { MonthAnchor, YearItem, YearProject, YearProjectBlock } from "../../types";
import { formatPct } from "../stats/statsFormat";
import { YearCard, type CardPlace } from "./YearFrame";
import { citedProjects, portraitParts, sentenceHours } from "./yearLayout";

/** Opens the monthly report of an anchor at its project. */
export type OpenAnchor = (anchor: MonthAnchor) => void;

/** The time after an item; a link to the first monthly section it cites. */
function When({ item, onOpen }: { item: { when: string; anchors: MonthAnchor[] }; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  if (!item.when) return null;
  const first = item.anchors[0];
  if (!first) return <span className="year-when">{item.when}</span>;
  const months = [...new Set(item.anchors.map((a) => a.month))].join(", ");
  return (
    <button
      type="button"
      className="year-when"
      onClick={() => onOpen(first)}
      title={ty.openMonth(months)}
    >
      {item.when}
    </button>
  );
}

/** The projects an item cites, on a quiet line under it; nothing when it cites none. */
function Cited({ anchors, names }: { anchors: MonthAnchor[]; names: Map<number, string> }) {
  const cited = citedProjects(anchors, names);
  return cited.length > 0 ? <span className="year-cited">{cited.join(" · ")}</span> : null;
}

function Mark({ item }: { item: YearItem }) {
  const ty = useLanguage().t.year;
  if (!item.level) return null;
  return (
    <span className={`year-mark ${item.level === "memorable" ? "is-memorable" : ""}`}>
      {item.level === "memorable" ? ty.memorable : ty.milestone}
    </span>
  );
}

/** The year's achievements as a front page: the lead as a headline, the others in columns. */
export function FrontPageCard({
  items,
  projectNames,
  onOpen,
  ...place
}: CardPlace & { items: YearItem[]; projectNames: Map<number, string>; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  const [lead, ...rest] = items;
  return (
    <YearCard {...place} tone="light" label={ty.achievements} wide className="year-front">
      {lead && (
        <div className="year-front-lead">
          <div>
            <Mark item={lead} />
            <h3 className="year-front-headline">{lead.text}</h3>
          </div>
          <aside className="year-front-aside">
            <When item={lead} onOpen={onOpen} />
            <Cited anchors={lead.anchors} names={projectNames} />
          </aside>
        </div>
      )}
      <div className="year-front-cols">
        {rest.map((item, i) => (
          <article key={i}>
            <div className="year-front-meta">
              <Mark item={item} />
              <When item={item} onOpen={onOpen} />
            </div>
            <p className="year-front-text">{item.text}</p>
            <Cited anchors={item.anchors} names={projectNames} />
          </article>
        ))}
      </div>
    </YearCard>
  );
}

/** One key project: its name very large, its essence and numbers, the first memorable item
 *  beside the name, and its months as bars with its milestones numbered under them. */
export function PortraitCard({
  block,
  numbers,
  onOpen,
  ...place
}: CardPlace & { block: YearProjectBlock; numbers: YearProject | undefined; onOpen: OpenAnchor }) {
  const { lang, t } = useLanguage();
  const ty = t.year;
  const { quote, milestones, pins } = portraitParts(block.items);
  const minutes = numbers?.monthMinutes ?? [];
  const max = Math.max(1, ...minutes);
  return (
    <YearCard {...place} tone="light" label={ty.keyProject} wide className="year-portrait">
      <div className="year-portrait-top">
        <div className="year-portrait-head">
          <h3 className="year-portrait-name">
            <ProjectName name={block.name} />
          </h3>
          {block.essence && <p className="year-portrait-essence">{block.essence}</p>}
          <p className="year-portrait-stats">
            {block.stats}
            {numbers && ` · ${ty.shareOfYear(formatPct(numbers.sharePct))}`}
          </p>
        </div>
        {quote && (
          <blockquote className="year-portrait-quote">
            <p>{quote.text}</p>
            <footer>
              <Mark item={quote} />
              <When item={quote} onOpen={onOpen} />
            </footer>
          </blockquote>
        )}
      </div>
      {minutes.length === 12 && (
        <div className="year-portrait-strip" role="img" aria-label={ty.monthsAria}>
          <div className="year-portrait-bars">
            {minutes.map((m, i) => (
              <div key={i}>
                <i
                  className={m > 0 ? "" : "off"}
                  style={m > 0 ? { height: `${Math.max(4, (m / max) * 100)}%` } : undefined}
                />
              </div>
            ))}
          </div>
          <div className="year-portrait-months">
            {minutes.map((_, i) => (
              <span key={i}>
                {monthName(lang, i)}
                {pins[i + 1] && <b className="year-portrait-pin">{pins[i + 1].join(" ")}</b>}
              </span>
            ))}
          </div>
        </div>
      )}
      <ol className="year-portrait-milestones" style={{ gridTemplateColumns: `repeat(${Math.max(1, milestones.length)}, 1fr)` }}>
        {milestones.map(({ item, number }) => (
          <li key={number}>
            <div className="year-front-meta">
              <b className="year-portrait-pin">{number}</b>
              <Mark item={item} />
              <When item={item} onOpen={onOpen} />
            </div>
            <p>{item.text}</p>
          </li>
        ))}
      </ol>
    </YearCard>
  );
}

/** The remaining projects as an index: name, a dotted leader to hours and month, one line. */
export function OtherProjectsCard({
  blocks,
  numbers,
  onOpen,
  ...place
}: CardPlace & { blocks: YearProjectBlock[]; numbers: YearProject[]; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="light" label={ty.otherProjects} wide className="year-index">
      <ol className="year-index-list">
        {blocks.map((b) => {
          const item = b.items[0];
          const minutes = numbers.find((p) => p.name === b.name)?.activeMinutes;
          return (
            <li key={b.name}>
              <div className="year-index-head">
                <span className="year-index-name">
                  <ProjectName name={b.name} />
                </span>
                <span className="year-index-leader" aria-hidden />
                {minutes !== undefined && (
                  <span className="year-index-hours">{ty.hoursPhrase(sentenceHours(minutes))}</span>
                )}
                {item && <When item={item} onOpen={onOpen} />}
              </div>
              {item && <p className="year-index-text">{item.text}</p>}
            </li>
          );
        })}
      </ol>
    </YearCard>
  );
}
