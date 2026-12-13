// The year in review's narrative cards: achievements, chronicle, one card per key project,
// the other projects, foundations and the closing with the motto. Each item's time opens the
// monthly report it cites at its project.

import { useLanguage } from "../../i18n";
import type { MonthAnchor, YearFoundation, YearItem, YearNarrative, YearProjectBlock } from "../../types";
import { YearCard } from "./YearCards";

/** Opens the monthly report of an anchor at its project. */
export type OpenAnchor = (anchor: MonthAnchor) => void;

interface CardPlace {
  index: number;
  total: number;
  seen: boolean;
}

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

export function AchievementsCard({
  items,
  onOpen,
  ...place
}: CardPlace & { items: YearItem[]; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="deep" label={ty.achievements}>
      <ol className="year-achievements">
        {items.map((item, i) => (
          <li key={i} className={item.level === "memorable" ? "is-memorable" : ""}>
            <span className="year-achievement-mark">
              {item.level === "memorable" ? ty.memorable : ty.milestone}
            </span>
            <span className="year-achievement-text">{item.text}</span>
            <When item={item} onOpen={onOpen} />
          </li>
        ))}
      </ol>
    </YearCard>
  );
}

export function ChronicleCard({
  narrative,
  onOpen,
  ...place
}: CardPlace & { narrative: YearNarrative; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="light" label={ty.chronicle}>
      <ol
        className="year-chronicle"
        // Months run down the first column, then the second.
        style={{ gridTemplateRows: `repeat(${Math.ceil(narrative.chronicle.length / 2)}, auto)` }}
      >
        {narrative.chronicle.map((line, i) => {
          const first = line.anchors[0];
          return (
            <li key={i} className={line.text === null ? "is-missing" : ""}>
              {first ? (
                <button type="button" className="year-chronicle-month" onClick={() => onOpen(first)}>
                  {line.month}
                </button>
              ) : (
                <span className="year-chronicle-month">{line.month}</span>
              )}
              <span className="year-chronicle-text">{line.text ?? ty.noMonthlyReport}</span>
            </li>
          );
        })}
      </ol>
    </YearCard>
  );
}

export function KeyProjectCard({
  block,
  onOpen,
  ...place
}: CardPlace & { block: YearProjectBlock; onOpen: OpenAnchor }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="light" label={ty.keyProject} className="year-key-project">
      <h3 className="year-project-title">{block.name}</h3>
      {block.stats && <p className="year-project-stats">{block.stats}</p>}
      <ol className="year-milestones">
        {block.items.map((item, i) => (
          <li key={i}>
            <When item={item} onOpen={onOpen} />
            <span className="year-milestone-text">{item.text}</span>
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
  ...place
}: CardPlace & { foundations: YearFoundation[] }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="light" label={ty.foundations}>
      <ul className="year-foundations">
        {foundations.map((f, i) => (
          <li key={i}>
            <span className="year-foundation-name">{f.name}</span>
            <span className="year-foundation-text">{f.text}</span>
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
  ...place
}: CardPlace & { narrative: YearNarrative; busy: boolean; onAnotherMotto: () => void }) {
  const ty = useLanguage().t.year;
  return (
    <YearCard {...place} tone="lightest" className="year-closing">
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
      <p className="year-closing-stays">{ty.staysHere}</p>
    </YearCard>
  );
}
