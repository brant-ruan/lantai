// The year in review's last card, set like a book's colophon: an orchid drawn over the closing
// paragraph, and the paragraph and the motto as one group, bottom-aligned (the motto vertical when it is Chinese, the seal at its
// foot in the Lantai themes, an accent mark over the paragraph in others), or without a
// narrative the year's numbers in one sentence; at the foot the year, what the review was
// written from and by which model, "Another motto" and "Back to the start".

import type { CSSProperties } from "react";
import { useLanguage } from "../../i18n";
import type { YearNarrative, YearStats } from "../../types";
import { BackToStart, YearCard, YearSeal, type CardPlace } from "./YearFrame";
import { Orchid } from "./YearOrchid";
import { closingNumbers, longestClause, setsVertically, sexagenaryName } from "./yearLayout";

export function ColophonCard({
  y,
  narrative,
  written,
  busy,
  onAnotherMotto,
  onBackToStart,
  ...place
}: CardPlace & {
  y: YearStats;
  narrative: YearNarrative | null;
  /** What the narrative was written from and by, when there is one. */
  written: { monthsRead: number; engine: string | null } | null;
  busy: boolean;
  onAnotherMotto: () => void;
  onBackToStart: () => void;
}) {
  const ty = useLanguage().t.year;
  const motto = narrative?.motto ?? "";
  const hasSeal = sexagenaryName(y.year, ty.stems, ty.branches) !== null;
  const seal = <YearSeal year={y.year} />;
  return (
    <YearCard {...place} tone="lightest" label={ty.closing} wide className="year-colophon">
      <div className="year-colophon-body">
        <div className="year-colophon-text">
          <Orchid className="year-orchid" />
          {!motto && seal}
          {!hasSeal && <div className="year-closing-mark" aria-hidden />}
          {narrative?.closing ? (
            <p className="year-closing-paragraph">{narrative.closing}</p>
          ) : (
            <p className="year-closing-text">{ty.closingSentence(closingNumbers(y))}</p>
          )}
        </div>
        {motto && (
          <figure
            className={`year-motto ${setsVertically(motto) ? "is-vertical" : ""}`}
            style={{ "--motto-chars": longestClause(motto) } as CSSProperties}
          >
            <blockquote>{motto}</blockquote>
            {/* The seal at the motto's foot, as on calligraphy. */}
            {seal}
          </figure>
        )}
      </div>
      <footer className="year-colophon-foot">
        <span className="year-colophon-year">{y.year}</span>
        {written && <span>{ty.colophonFrom(written.monthsRead)}</span>}
        {written?.engine && <span>{written.engine}</span>}
        <span className="year-colophon-actions">
          {motto && (
            <button type="button" className="year-colophon-action" onClick={onAnotherMotto} disabled={busy}>
              {ty.anotherMotto}
            </button>
          )}
          <BackToStart onClick={onBackToStart} />
        </span>
      </footer>
    </YearCard>
  );
}
