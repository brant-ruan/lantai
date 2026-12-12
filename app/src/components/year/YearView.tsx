// The year in review page: a header with the year selector, then one card per screen with
// scroll snapping. It fills the workspace without the sidebar. While it is open, View > Next
// Card / Previous Card are enabled and arrive through `cardStepRef`.

import { useCallback, useEffect, useRef, useState, type MutableRefObject } from "react";
import { api } from "../../api";
import { prefersReducedMotion } from "../../hooks/useCountUp";
import { useLanguage } from "../../i18n";
import type { YearStats, YearsResponse } from "../../types";
import {
  AgentsCard,
  ClosingCard,
  CoverCard,
  OverviewCard,
  PlaceholderCard,
  ProjectsCard,
} from "./YearCards";
import { RhythmCard } from "./YearRhythm";

interface YearViewProps {
  years: YearsResponse | null;
  year: number | null;
  data: YearStats | null;
  loading: boolean;
  onSelectYear: (year: number) => void;
  onOpenDay: (date: string) => void;
  onClose: () => void;
  /** Set by the page: moves one card forward (1) or back (-1). */
  cardStepRef: MutableRefObject<((step: 1 | -1) => void) | null>;
}

const CARD_COUNT = 9;

export function YearView(props: YearViewProps) {
  const { t } = useLanguage();
  const ty = t.year;
  const scrollRef = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState<Set<number>>(() => new Set());

  useEffect(() => {
    void api.setYearCardKeys(true).catch(() => {});
    return () => void api.setYearCardKeys(false).catch(() => {});
  }, []);

  const step = useCallback((delta: 1 | -1) => {
    const el = scrollRef.current;
    if (!el) return;
    const current = Math.round(el.scrollTop / el.clientHeight);
    const next = Math.max(0, Math.min(CARD_COUNT - 1, current + delta));
    el.scrollTo({
      top: next * el.clientHeight,
      behavior: prefersReducedMotion() ? "auto" : "smooth",
    });
  }, []);
  props.cardStepRef.current = step;
  useEffect(() => () => void (props.cardStepRef.current = null), [props.cardStepRef]);

  // A card counts as seen once it is the card most on screen; it then fades in and counts up.
  // Read from the scroll position: IntersectionObserver with this root does not fire after
  // scrolling in WebKit. A refresh of the same year keeps the place; another year starts from
  // the cover.
  const data = props.data;
  const shownYear = data && data.activeDays > 0 ? data.year : null;
  const markCurrent = useCallback(() => {
    const el = scrollRef.current;
    if (!el || el.clientHeight === 0) return;
    const current = Math.round(el.scrollTop / el.clientHeight);
    setSeen((prev) => (prev.has(current) ? prev : new Set([...prev, current])));
  }, []);
  useEffect(() => {
    const root = scrollRef.current;
    if (!root || shownYear === null) return;
    root.scrollTop = 0;
    setSeen(new Set([0]));
  }, [shownYear]);

  const offered = props.years?.years ?? [];
  const card = (i: number) => ({ index: i, total: CARD_COUNT, seen: seen.has(i) });

  return (
    <section className="year-page">
      <header className="year-header">
        <button type="button" className="btn-icon year-close" onClick={props.onClose} title={ty.close} aria-label={ty.close}>
          ←
        </button>
        <h1 className="year-header-title">{ty.title}</h1>
        <div className="year-selector" role="tablist" aria-label={ty.yearLabel}>
          {offered.map((y) => (
            <button
              key={y}
              type="button"
              role="tab"
              aria-selected={y === props.year}
              className={y === props.year ? "active" : ""}
              onClick={() => props.onSelectYear(y)}
            >
              {y}
            </button>
          ))}
        </div>
        {props.loading && <span className="year-loading">{ty.loading}</span>}
      </header>
      <div className="year-scroll" ref={scrollRef} onScroll={markCurrent}>
        {data && data.activeDays > 0 ? (
          <>
            <CoverCard y={data} {...card(0)} />
            <OverviewCard y={data} {...card(1)} />
            <PlaceholderCard {...card(2)} tone="deep" label={ty.achievements} hint={ty.achievementsHint} />
            <RhythmCard y={data} {...card(3)} onOpenDay={props.onOpenDay} />
            <AgentsCard y={data} {...card(4)} />
            <PlaceholderCard {...card(5)} tone="light" label={ty.chronicle} hint={ty.chronicleHint} />
            <ProjectsCard y={data} {...card(6)} />
            <PlaceholderCard {...card(7)} tone="light" label={ty.foundations} hint={ty.foundationsHint} />
            <ClosingCard y={data} {...card(8)} />
          </>
        ) : (
          !props.loading && <div className="empty-state">{ty.empty}</div>
        )}
      </div>
    </section>
  );
}
