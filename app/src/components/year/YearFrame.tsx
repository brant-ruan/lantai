// The frame every year-in-review card shares: a solid tone, a running head (the card's number,
// its label and a fine rule) and the content at one fixed top. Also the pieces several
// cards use: a numeral that counts up, a sentence with its numbers set apart, the seal with the
// year's name, the narrative placeholder and the button back to the cover.

import type { ReactNode } from "react";
import { useCountUp } from "../../hooks/useCountUp";
import { useLanguage } from "../../i18n";
import type { YearStats } from "../../types";
import { formatInt } from "../stats/statsFormat";
import { sexagenaryName, templateParts } from "./yearLayout";

export type CardTone = "deep" | "light" | "lightest";

/** Where a card sits in the page; passed to every card. */
export interface CardPlace {
  index: number;
  seen: boolean;
}

export interface CardProps extends CardPlace {
  y: YearStats;
}

/** One screen of the page. `wide` cards use the whole editorial width; the others keep a
 *  reading width. */
export function YearCard(props: CardPlace & {
  tone: CardTone;
  label: string;
  wide?: boolean;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section
      className={`year-card year-card--${props.tone} ${props.seen ? "is-seen" : ""} ${props.className ?? ""}`}
    >
      <header className="year-head">
        <span className="year-head-num">{String(props.index + 1).padStart(2, "0")}</span>
        <h2 className="year-head-label">{props.label}</h2>
        <span className="year-head-rule" aria-hidden />
      </header>
      <div className={`year-card-inner ${props.wide ? "is-wide" : ""}`}>{props.children}</div>
    </section>
  );
}

/** A numeral that counts up once its card is seen. */
export function Big({ value, run }: { value: number; run: boolean }) {
  return <>{formatInt(useCountUp(value, run))}</>;
}

/** A sentence from a locale template (`"{0} days over {1}"`) with its numbers set apart. */
export function Said({ template, values }: { template: string; values: ReactNode[] }) {
  return (
    <>
      {templateParts(template).map((part, i) =>
        typeof part === "number" ? (
          <em key={i} className="year-said-num">
            {values[part]}
          </em>
        ) : (
          <span key={i} className="year-said-text">
            {part}
          </span>
        ),
      )}
    </>
  );
}

/** A narrative card before the narrative is generated: what it will hold. */
export function PlaceholderCard(props: CardPlace & { tone: CardTone; label: string; hint: string }) {
  const { t } = useLanguage();
  return (
    <YearCard {...props} className="year-placeholder">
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

/** The cinnabar seal with the year's sexagenary name, in every theme; nothing in a language
 *  whose locale has no stems and branches. */
export function YearSeal({ year }: { year: number }) {
  const ty = useLanguage().t.year;
  const name = sexagenaryName(year, ty.stems, ty.branches);
  if (!name) return null;
  return (
    <div className="year-seal" aria-hidden>
      {name}
    </div>
  );
}
