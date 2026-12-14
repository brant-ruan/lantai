// The year in review page: a header with the year selector and the narrative's actions, then
// one card per screen with scroll snapping. It fills the workspace without the sidebar. While
// it is open, View > Next Card / Previous Card are enabled and arrive through `cardStepRef`.
// The header's menu opens the version history in place of the cards; Save as image saves the
// card on screen as a PNG.

import { useDirectory } from "../project/Directory";
import {
  Fragment,
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type MutableRefObject,
  type ReactNode,
} from "react";
import { api } from "../../api";
import { isTextInput, modalOpen } from "../../dom";
import { errorText } from "../../errors";
import { readItem, storeItem } from "../../storage";
import { VersionHistory } from "../report/VersionHistory";
import { DropdownMenu } from "../DropdownMenu";
import { ProgressRing } from "../ProgressRing";
import { prefersReducedMotion } from "../../hooks/useCountUp";
import type { YearJob } from "../../hooks/useYearView";
import { formatMonthDay, useLanguage } from "../../i18n";
import type { ReportVersion, YearNarrativeState, YearStats, YearsResponse } from "../../types";
import { ColophonCard } from "./YearColophon";
import { CoverCard } from "./YearCover";
import { DayCard } from "./YearDay";
import { PlaceholderCard, type CardPlace } from "./YearFrame";
import { MonthsCard } from "./YearMonths";
import { AgentsCard, ProjectsCard, WeightCard } from "./YearNumbers";
import {
  FrontPageCard,
  OtherProjectsCard,
  PortraitCard,
  type OpenAnchor,
} from "./YearNarrative";
import { cardKeyStep, visibleCard } from "./yearLayout";

/** The folder the last card image was saved to. */
const IMAGE_DIR_KEY = "lantai.year.imageDir";

/** Resolves once the page has painted the current state (after two animation frames). */
const nextPaint = () =>
  new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));

interface YearViewProps {
  years: YearsResponse | null;
  year: number | null;
  data: YearStats | null;
  narrative: YearNarrativeState | null;
  loading: boolean;
  job: YearJob | null;
  error: string | null;
  onSelectYear: (year: number) => void;
  onOpenDay: (date: string) => void;
  onOpenAnchor: OpenAnchor;
  onGenerate: (update: boolean) => void;
  onAnotherMotto: () => void;
  /** The year's versions while its history is open, else null. */
  versions: ReportVersion[] | null;
  onOpenHistory: () => void;
  onCloseHistory: () => void;
  onRestoreVersion: (versionId: number) => void;
  onStop: () => void;
  onClose: () => void;
  /** Set by the page: moves one card forward (1) or back (-1). */
  cardStepRef: MutableRefObject<((step: 1 | -1) => void) | null>;
}

type Pending = "generate" | "update" | "regenerate" | null;

export function YearView(props: YearViewProps) {
  const { t, lang } = useLanguage();
  const ty = t.year;
  const scrollRef = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState<Set<number>>(() => new Set());
  const [current, setCurrent] = useState(0);
  const [pending, setPending] = useState<Pending>(null);
  const [copied, setCopied] = useState<"idle" | "copied" | "failed">("idle");
  const [image, setImage] = useState<"idle" | "saving" | "saved">("idle");
  const [imageError, setImageError] = useState<string | null>(null);

  useEffect(() => {
    void api.setYearCardKeys(true).catch(() => {});
    return () => void api.setYearCardKeys(false).catch(() => {});
  }, []);

  const tree = useDirectory();
  const data = props.data;
  const story = props.narrative?.narrative ?? null;
  const busy = props.job !== null;
  const running = props.job !== null && props.job.year === props.year;

  // The cards, in order (docs/SPEC.md, "The page"). Key projects get a card each.
  const cards: Array<{ label: string; render: (place: CardPlace) => ReactNode }> = [];
  const add = (label: string, render: (place: CardPlace) => ReactNode) =>
    cards.push({ label, render });
  if (data && data.activeDays > 0) {
    const keyProjects = story?.projects.filter((p) => p.key) ?? [];
    // Narrative items cite projects by ID; their names come from the year's numbers.
    const projectNames = new Map(data.projects.map((pr) => [pr.projectId, tree.display(pr.name)]));
    const others = story?.projects.filter((p) => !p.key) ?? [];
    add(ty.title, (p) => (
      <CoverCard y={data} headline={story?.headline || null} onOpenDay={props.onOpenDay} {...p} />
    ));
    add(ty.weight, (p) => <WeightCard y={data} {...p} />);
    add(ty.achievements, (p) =>
      story && story.achievements.length > 0 ? (
        <FrontPageCard
          items={story.achievements}
          projectNames={projectNames}
          onOpen={props.onOpenAnchor}
          {...p}
        />
      ) : (
        <PlaceholderCard {...p} tone="light" label={ty.achievements} hint={ty.achievementsHint} />
      ),
    );
    add(story && story.chapters.length > 0 ? ty.chapters : ty.months, (p) => (
      <MonthsCard
        y={data}
        unreported={props.narrative?.unreportedMonths ?? []}
        chapters={story?.chapters ?? []}
        projectNames={projectNames}
        onOpen={props.onOpenAnchor}
        {...p}
      />
    ));
    add(ty.day, (p) => <DayCard y={data} onOpenDay={props.onOpenDay} {...p} />);
    add(ty.agents, (p) => <AgentsCard y={data} {...p} />);
    if (keyProjects.length > 0) {
      for (const block of keyProjects) {
        const numbers = data.projects.find((pr) => pr.name === block.name);
        add(tree.display(block.name), (p) => (
          <PortraitCard block={block} numbers={numbers} onOpen={props.onOpenAnchor} {...p} />
        ));
      }
    } else {
      add(ty.projectsTitle, (p) => <ProjectsCard y={data} {...p} />);
    }
    if (others.length > 0) {
      add(ty.otherProjects, (p) => (
        <OtherProjectsCard blocks={others} numbers={data.projects} onOpen={props.onOpenAnchor} {...p} />
      ));
    }
    const written = story && props.narrative
      ? { monthsRead: props.narrative.monthsRead, engine: props.narrative.engine }
      : null;
    add(ty.closing, (p) => (
      <ColophonCard
        y={data}
        narrative={story}
        written={written}
        busy={busy}
        onAnotherMotto={props.onAnotherMotto}
        onBackToStart={() => toStart()}
        {...p}
      />
    ));
  }
  const total = cards.length;
  const totalRef = useRef(total);
  totalRef.current = total;

  const step = useCallback((delta: 1 | -1) => {
    const el = scrollRef.current;
    if (!el || !el.clientHeight || !totalRef.current) return;
    const current = visibleCard(el.scrollTop, el.clientHeight, totalRef.current);
    const next = Math.max(0, Math.min(totalRef.current - 1, current + delta));
    el.scrollTo({
      top: next * el.clientHeight,
      behavior: prefersReducedMotion() ? "auto" : "smooth",
    });
  }, []);
  // Back to the cover in one jump: a smooth scroll across every card replays each one on the
  // way, and in WebKit a long smooth scroll in a snapping box can stall before it arrives.
  const toStart = useCallback(() => {
    const el = scrollRef.current;
    if (!el) return;
    el.scrollTo({ top: 0, behavior: "auto" });
    el.focus({ preventScroll: true });
  }, []);
  props.cardStepRef.current = step;
  useEffect(() => () => void (props.cardStepRef.current = null), [props.cardStepRef]);

  // A card counts as seen once it is the card most on screen; it then fades in and counts up.
  // Read from the scroll position: IntersectionObserver with this root does not fire after
  // scrolling in WebKit. A refresh of the same year keeps the place; another year starts from
  // the cover.
  const shownYear = data && data.activeDays > 0 ? data.year : null;
  const markCurrent = useCallback(() => {
    const el = scrollRef.current;
    if (!el || el.clientHeight === 0) return;
    const at = visibleCard(el.scrollTop, el.clientHeight, totalRef.current);
    setCurrent(at);
    setSeen((prev) => (prev.has(at) ? prev : new Set([...prev, at])));
  }, []);
  // A dot jumps to its card: smoothly to a neighbour, at once further away (a long smooth
  // scroll replays every card on the way and can stall in WebKit, as for toStart).
  const goTo = useCallback((index: number) => {
    const el = scrollRef.current;
    if (!el) return;
    const near = Math.abs(index - Math.round(el.scrollTop / el.clientHeight)) <= 1;
    el.scrollTo({
      top: index * el.clientHeight,
      behavior: near && !prefersReducedMotion() ? "smooth" : "auto",
    });
    el.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    const root = scrollRef.current;
    if (!root || shownYear === null) return;
    root.scrollTop = 0;
    setCurrent(0);
    setSeen(new Set([0]));
    // The arrow keys act on the focused card scroller (see onCardKeyDown).
    root.focus({ preventScroll: true });
  }, [shownYear]);

  // The arrow keys step one card: Up and Left back, Down and Right on. One of the exceptions
  // to "shortcuts live only on the menu" (AGENTS.md, "Native menu"): plain arrows cannot be
  // accelerators. WebKit does not focus a clicked div, so a click on the cards focuses it.
  const onCardKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const delta = cardKeyStep(e);
    if (delta === null || isTextInput(e.target) || modalOpen()) return;
    e.preventDefault();
    step(delta);
  };
  useEffect(() => {
    setPending(null);
  }, [props.year]);

  const offered = props.years?.years ?? [];
  const statusOf = (i: number) => props.years?.narratives[i] ?? "notGenerated";
  const n = props.narrative;
  const status = n?.status ?? "notGenerated";

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(tree.markdown(n?.copyMarkdown ?? ""));
      setCopied("copied");
    } catch {
      setCopied("failed");
    }
    window.setTimeout(() => setCopied("idle"), 1500);
  };

  // The card on screen as a PNG: the scroller's box is the card (cards snap to fill it); the
  // dots are hidden while the web view takes the snapshot.
  const saveImage = async () => {
    const el = scrollRef.current;
    if (!el || image === "saving") return;
    const box = el.getBoundingClientRect();
    // Keep spaces and path separators out of the suggested filename.
    const label = (cards[current]?.label ?? "")
      .replace(/[\s/\\:]+/g, "-")
      .replace(/-{2,}/g, "-")
      .replace(/^-|-$/g, "");
    setImage("saving");
    setImageError(null);
    await nextPaint();
    try {
      const path = await api.saveYearCardImage({
        rect: { x: box.left, y: box.top, width: box.width, height: box.height },
        prompt: ty.saveImagePrompt,
        fileName: `lantai-${props.year ?? ""}-${String(current + 1).padStart(2, "0")}-${label}.png`,
        start: readItem(IMAGE_DIR_KEY),
      });
      if (path) {
        storeItem(IMAGE_DIR_KEY, path.slice(0, path.lastIndexOf("/")) || "/");
        setImage("saved");
        window.setTimeout(() => setImage("idle"), 1500);
      } else {
        setImage("idle");
      }
    } catch (e) {
      setImage("idle");
      setImageError(errorText(e));
    }
  };

  const requests =
    pending === "update" ? (n?.updateRequests ?? 0) : (n?.generateRequests ?? 0);
  const start = () => {
    if (pending) props.onGenerate(pending === "update");
    setPending(null);
  };

  const meta = () => {
    if (running) {
      const steps = props.job?.steps;
      return (
        <span className="year-meta year-meta-progress">
          {steps && <ProgressRing done={steps.done} total={steps.total} />}
          {props.job?.progress || ty.loading}
          {steps && (
            <span className="year-meta-steps">
              {steps.done}/{steps.total}
            </span>
          )}
        </span>
      );
    }
    if (!n || n.status === "notGenerated") return null;
    const date = n.createdAt ? formatMonthDay(lang, n.createdAt.slice(0, 10)) : "";
    return (
      <span className="year-meta" title={n.status === "stale" ? ty.staleNote : undefined}>
        {ty.writtenBy(n.engine ?? "?", date, n.monthsRead)}
        {n.status === "stale" && <span className="year-meta-stale"> · {ty.status.stale}</span>}
      </span>
    );
  };

  const canGenerate = (n?.generateRequests ?? 0) > 0;
  const actions = () => {
    if (running) {
      return (
        <button type="button" className="btn btn-ghost btn-sm" onClick={props.onStop}>
          {ty.stop}
        </button>
      );
    }
    return (
      <>
        {!props.versions && (
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            disabled={image === "saving" || total === 0}
            onClick={() => void saveImage()}
          >
            {image === "saving" ? ty.savingImage : image === "saved" ? ty.savedImage : ty.saveImage}
          </button>
        )}
        {n?.copyMarkdown && (
          <button type="button" className="btn btn-ghost btn-sm" onClick={() => void copy()}>
            {copied === "copied" ? ty.copied : copied === "failed" ? ty.copyFailed : ty.copy}
          </button>
        )}
        {status === "notGenerated" ? (
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={busy || !canGenerate}
            onClick={() => setPending("generate")}
          >
            {ty.generate}
          </button>
        ) : (
          <span className="year-split">
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={busy || status !== "stale" || n?.updateRequests == null}
              onClick={() => setPending("update")}
            >
              {ty.update}
            </button>
            <DropdownMenu label="" tip={ty.moreActions} disabled={busy}>
              {(close) => (
                <>
                  <button
                    type="button"
                    className="dropdown-item"
                    disabled={!canGenerate}
                    onClick={() => {
                      close();
                      setPending("regenerate");
                    }}
                  >
                    {ty.regenerate}
                  </button>
                  <button
                    type="button"
                    className="dropdown-item"
                    onClick={() => {
                      close();
                      if (props.versions) props.onCloseHistory();
                      else props.onOpenHistory();
                    }}
                  >
                    {ty.versionHistory}
                  </button>
                </>
              )}
            </DropdownMenu>
          </span>
        )}
      </>
    );
  };

  const unreported = n?.unreportedMonths ?? [];
  return (
    <section className={`year-page ${image === "saving" ? "is-capturing" : ""}`}>
      <header className="year-header">
        <button type="button" className="btn-icon year-close" onClick={props.onClose} title={ty.close} aria-label={ty.close}>
          ←
        </button>
        <h1 className="year-header-title">{ty.title}</h1>
        <div className="year-selector" role="tablist" aria-label={ty.yearLabel}>
          {offered.map((y, i) => (
            <button
              key={y}
              type="button"
              role="tab"
              aria-selected={y === props.year}
              className={`${y === props.year ? "active" : ""} is-${statusOf(i)}`}
              title={ty.status[statusOf(i)]}
              onClick={() => props.onSelectYear(y)}
            >
              {y}
              <span className="year-status-dot" aria-hidden />
            </button>
          ))}
        </div>
        {props.loading && !running && <span className="year-loading">{ty.loading}</span>}
        <div className="year-header-actions">
          {meta()}
          {data && data.activeDays > 0 && actions()}
        </div>
      </header>
      {(pending || props.error || imageError || (!running && n && !canGenerate && status === "notGenerated")) && (
        <div className="year-bar" role="status">
          {pending ? (
            <>
              <span>
                {pending === "update" ? ty.confirmUpdate(requests) : ty.confirmGenerate(requests)}
                {unreported.length > 0 && ` ${ty.unreported(unreported.join(", "))}`}
              </span>
              <button type="button" className="btn btn-primary btn-sm" onClick={start}>
                {ty.start}
              </button>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => setPending(null)}>
                {ty.cancel}
              </button>
            </>
          ) : props.error || imageError ? (
            <span className="year-bar-error">{props.error ?? imageError}</span>
          ) : (
            <span>{ty.noMonthly}</span>
          )}
        </div>
      )}
      {props.versions && (
        <div className="year-history">
          <VersionHistory
            versions={props.versions}
            onBack={props.onCloseHistory}
            onRestore={props.onRestoreVersion}
          />
        </div>
      )}
      <div className="year-stage" hidden={props.versions !== null}>
        <div
          className="year-scroll"
          ref={scrollRef}
          tabIndex={-1}
          onScroll={markCurrent}
          onKeyDown={onCardKeyDown}
          onMouseDown={() => scrollRef.current?.focus({ preventScroll: true })}
        >
          {total > 0
            ? cards.map(({ render }, index) => (
                <Fragment key={index}>{render({ index, seen: seen.has(index) })}</Fragment>
              ))
            : !props.loading && <div className="empty-state">{ty.empty}</div>}
        </div>
        {total > 1 && (
          <nav className="year-dots" aria-label={ty.cardsNav}>
            {cards.map(({ label }, index) => (
              <button
                key={index}
                type="button"
                className={`year-dot ${index === current ? "is-current" : ""}`}
                aria-label={label}
                aria-current={index === current ? "step" : undefined}
                onClick={() => goTo(index)}
              >
                <span className="year-dot-label">{label}</span>
              </button>
            ))}
          </nav>
        )}
      </div>
    </section>
  );
}
