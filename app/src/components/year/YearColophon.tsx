// The year in review's last card, set like a book's colophon: the closing paragraph with the
// motto beside it (vertical when it is Chinese), or without a narrative the year's numbers in
// one sentence; the seal in the Lantai themes, an accent mark in others; and at the foot the
// year, what the review was written from and by which model, and "Back to the start".

import type { CSSProperties } from "react";
import { useLanguage } from "../../i18n";
import type { YearNarrative, YearStats } from "../../types";
import { BackToStart, YearCard, type CardPlace } from "./YearFrame";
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
  return (
    <YearCard {...place} tone="lightest" label={ty.closing} wide className="year-colophon">
      <div className="year-colophon-body">
        <div className="year-colophon-text">
          <div className="year-seal" aria-hidden>
            {sexagenaryName(y.year, ty.stems, ty.branches)}
          </div>
          <div className="year-closing-mark" aria-hidden />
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
      </div>
      <footer className="year-colophon-foot">
        <span className="year-colophon-year">{y.year}</span>
        {written && <span>{ty.colophonFrom(written.monthsRead)}</span>}
        {written?.engine && <span>{written.engine}</span>}
        <BackToStart onClick={onBackToStart} />
      </footer>
    </YearCard>
  );
}
