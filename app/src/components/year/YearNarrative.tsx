// The year in review's narrative cards: the front page (the lead achievement as a headline,
// the others in columns), one portrait per key project, the other projects, foundations and
// the closing with the motto. The chapters are drawn on the months card (`YearMonths.tsx`).
// Each item's time opens the monthly report it cites at its project.

import { monthName, useLanguage } from "../../i18n";
import type {
  MonthAnchor,
  YearFoundation,
  YearItem,
  YearNarrative,
  YearProject,
  YearProjectBlock,
} from "../../types";
import { formatPct } from "../stats/statsFormat";
import { BackToStart, YearCard, type CardPlace } from "./YearFrame";
import { citedProjects, portraitParts } from "./yearLayout";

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
          <h3 className="year-portrait-name">{block.name}</h3>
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

export function OtherProjectsCard({
  blocks,
  onOpen,
  ...place
}: CardPlace & { blocks: YearProjectBlock[]; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="light" label={ty.otherProjects}>
      <ul className="year-other-projects">
        {blocks.map((b) => {
          const item = b.items[0];
          return (
            <li key={b.name}>
              <span className="year-other-name">{b.name}</span>
              <span className="year-other-text">{item?.text}</span>
              {item && <When item={item} onOpen={onOpen} />}
            </li>
          );
        })}
      </ul>
    </YearCard>
  );
}

export function FoundationsCard({
  foundations,
  projectNames,
  ...place
}: CardPlace & { foundations: YearFoundation[]; projectNames: Map<number, string> }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="light" label={ty.foundations}>
      <ul className="year-foundations">
        {foundations.map((f, i) => (
          <li key={i}>
            <span className="year-foundation-name">{f.name}</span>
            <span className="year-foundation-text">{f.text}</span>
            <Cited anchors={f.anchors} names={projectNames} />
          </li>
        ))}
      </ul>
    </YearCard>
  );
}

export function NarrativeClosingCard({
  narrative,
  busy,
  onAnotherMotto,
  onBackToStart,
  ...place
}: CardPlace & {
  narrative: YearNarrative;
  busy: boolean;
  onAnotherMotto: () => void;
  onBackToStart: () => void;
}) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="lightest" label={ty.closing} className="year-closing">
      <div className="year-closing-mark" aria-hidden />
      {narrative.closing && <p className="year-closing-paragraph">{narrative.closing}</p>}
      {narrative.motto && (
        <figure className="year-motto">
          <blockquote>{narrative.motto}</blockquote>
          <button
            type="button"
            className="btn btn-ghost btn-xs year-motto-again"
            onClick={onAnotherMotto}
            disabled={busy}
          >
            {ty.anotherMotto}
          </button>
        </figure>
      )}
      <BackToStart onClick={onBackToStart} />
    </YearCard>
  );
}
