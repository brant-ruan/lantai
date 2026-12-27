// The session drawer: a slice's turns, digest, assignment and note, opened from lists and anchors.

import { AssignmentPicker } from "../project/Picker";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { turnMarkdown, turnSummary } from "./turnSummary";
import { AgentBadge } from "../AgentBadge";
import { CopyButton } from "../CopyButton";
import { SharedHistory } from "./SharedHistory";
import type { DrawerPosition } from "../../hooks/useSliceDrawer";
import type { ProjectOption, SharedSource, SliceDetail, TurnDetail } from "../../types";
import { SplitHandle } from "../Resizable";
import { formatDateTime, useLanguage, useT } from "../../i18n";
import type { Messages } from "../../locales/en";
import { modelName } from "../../modelName";
import { assignmentOptions } from "../../projectOptions";
import { TurnMarkdown, TurnViewPills, useTurnView, type TurnView } from "./TurnMarkdown";

interface SliceDrawerProps {
  width: number;
  onResizeStart: (e: React.MouseEvent) => void;
  detail: SliceDetail | null;
  loading: boolean;
  projects: ProjectOption[];
  highlightTurn: number | null;
  digesting: boolean;
  /** The model alias reports are generated with now (null when none is configured). */
  currentModel: string | null;
  onClose: () => void;
  onFollow: (source: SharedSource, index: number, position: DrawerPosition) => void;
  onBack?: () => void;
  restore: DrawerPosition | null;
  sourceError: boolean;
  onJumpToTurn: (turnIndex: number) => void;
  onSaveNote: (sessionId: number, note: string | null) => Promise<void>;
  onSetSliceIgnoreState: (
    sliceId: number,
    state: "inherit" | "ignored" | "included",
  ) => Promise<void>;
  onAssignSliceOnly: (
    sliceId: number,
    projectId: number | null,
  ) => Promise<void>;
  onDigestSlice: (sliceId: number) => Promise<void>;
}

function TurnItemCard({
  turn,
  highlighted,
  view,
  turnRef,
}: {
  turn: TurnDetail;
  highlighted: boolean;
  /** How the agent's messages show; the user's prompt always shows as written. */
  view: TurnView;
  turnRef: (el: HTMLDivElement | null) => void;
}) {
  const td = useT().drawer;
  const [expanded, setExpanded] = useState(false);
  const { conclusion, tools, extraMessages } = turnSummary(turn.entries);

  return (
    <div
      ref={turnRef}
      className={`turn-card ${highlighted ? "highlighted" : ""}`}
    >
      <div className="turn-header">
        <span className="turn-index">T{turn.turnIndex}</span>
        <span className="turn-header-right">
          <CopyButton text={() => turnMarkdown(turn, td)} />
          <span className="muted-line">{turn.time}</span>
        </span>
      </div>
      <div className="turn-prompt">
        <strong>{td.user}</strong>{" "}
        {turn.userPrompt || td.noPrompt}
      </div>
      {turn.entries.map((item, idx) => {
        if (item.type === "user") {
          return (
            <div key={idx} className="turn-prompt turn-followup">
              <strong>{td.followup}</strong> <span className="muted-line">{item.time}</span>
              {"\n"}{item.text}
            </div>
          );
        }
        if (item.type === "agent" && idx === conclusion) {
          return (
            <div key={idx} className="turn-conclusion">
              <strong>{td.result}</strong>
              <TurnMarkdown text={item.text} view={view} />
            </div>
          );
        }
        if (!expanded) return null;
        if (item.type === "agent") {
          return (
            <div key={idx} className="turn-submsg">
              <TurnMarkdown text={item.text} view={view} />
            </div>
          );
        }
        const { tool } = item;
        return (
          <div key={idx} className="tool-line">
            <code>{tool.toolName}</code>
            {tool.target && (
              <span className="tool-target">{tool.target}</span>
            )}
            {(tool.added !== null || tool.removed !== null) && (
              <span className="tool-diff">
                (+{tool.added ?? 0} -{tool.removed ?? 0})
              </span>
            )}
            {tool.isError && (
              <span className="badge badge-err">{td.error}</span>
            )}
          </div>
        );
      })}
      {(tools > 0 || extraMessages > 0) && (
        <div className="turn-extra">
          <button
            type="button"
            className="btn btn-ghost btn-xs"
            aria-expanded={expanded}
            onClick={() => setExpanded((v) => !v)}
          >
            {td.details(expanded, tools, extraMessages)}
          </button>
        </div>
      )}
    </div>
  );
}

/** Which model wrote the digest and when, and whether generating now would digest the slice
 * again. */
function DigestModel({
  detail,
  currentModel,
  texts,
}: {
  detail: SliceDetail;
  currentModel: string | null;
  texts: Messages["drawer"];
}) {
  const { lang } = useLanguage();
  if (detail.digest?.kind === "raw") {
    return <div className="muted-line digest-model">{texts.digestNoModel}</div>;
  }
  const m = detail.digestModel;
  // Unknown: the digest may well be the current model's, so promise nothing.
  const other = currentModel !== null && m !== null && !m.aliases.includes(currentModel);
  return (
    <div className="muted-line digest-model">
      {m ? texts.digestModel(modelName(m.engine, m.aliases)) : texts.digestModelUnknown}
      {" · "}
      {detail.digestGeneratedAt
        ? texts.digestTime(formatDateTime(lang, detail.digestGeneratedAt))
        : texts.digestTimeUnknown}
      {detail.digestOutdated ? (
        <> · {texts.digestOutdated}</>
      ) : (
        other && <> · {detail.reuseAcrossModels
          ? texts.digestReused(currentModel)
          : texts.digestOtherModel(currentModel)}</>
      )}
    </div>
  );
}

export function SliceDrawer({
  width,
  onResizeStart,
  detail,
  loading,
  projects,
  highlightTurn,
  digesting,
  currentModel,
  onClose,
  onFollow,
  onBack,
  restore,
  sourceError,
  onJumpToTurn,
  onSaveNote,
  onSetSliceIgnoreState,
  onAssignSliceOnly,
  onDigestSlice,
}: SliceDrawerProps) {
  const tr = useT();
  const td = tr.drawer;
  const body = useRef<HTMLDivElement>(null);
  const [noteDraft, setNoteDraft] = useState(restore?.noteDraft ?? detail?.slice.userNote ?? "");
  const savedNote = useRef(detail?.slice.userNote);
  const turnRefs = useRef<Map<number, HTMLDivElement | null>>(new Map());
  const [turnView, setTurnView] = useTurnView();

  useEffect(() => {
    if (savedNote.current !== detail?.slice.userNote) {
      savedNote.current = detail?.slice.userNote;
      setNoteDraft(detail?.slice.userNote ?? "");
    }
  }, [detail?.slice.id, detail?.slice.userNote]);

  useLayoutEffect(() => {
    if (restore && body.current) {
      body.current.scrollTop = restore.scrollTop;
      return;
    }
    if (highlightTurn !== null && detail) {
      const el = turnRefs.current.get(highlightTurn);
      if (el) {
        el.scrollIntoView({ block: "start" });
      }
    }
  }, [highlightTurn, detail?.slice.id, restore]);

  const open = detail !== null || loading;
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div className="drawer-backdrop" onClick={onClose}>
      <aside
        className="drawer"
        style={{ width: `${width}px` }}
        onClick={(e) => e.stopPropagation()}
      >
        <SplitHandle onMouseDown={onResizeStart} label={td.resize} />
        <div className="drawer-inner">
          <div className="drawer-header">
            {onBack && (
              <button type="button" className="btn btn-secondary btn-sm drawer-back" onClick={onBack}>
                {td.sourceBack}
              </button>
            )}
            <div className="drawer-heading">
              <h3>
                {detail
                  ? `S${detail.slice.id} · ${detail.slice.title}`
                  : td.loading}
              </h3>
              {detail && (
                <div className="muted-line drawer-meta-line">
                  <AgentBadge agent={detail.slice.agent} name={detail.slice.agentName} />
                  {detail.slice.sliceDate} · {detail.slice.startTime}-{detail.slice.endTime} ·{" "}
                  {detail.slice.shortId} · {td.chars(detail.dehydratedChars)}
                </div>
              )}
            </div>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={onClose}
            >
              {tr.common.close}
            </button>
          </div>

          {loading || !detail ? (
            <div className="empty-state">{td.loadingDetails}</div>
          ) : (
            <div className="drawer-body" ref={body}>
              <SharedHistory
                sources={detail.sharedSources}
                error={sourceError}
                onFollow={(source, index) =>
                  onFollow(source, index, { scrollTop: body.current?.scrollTop ?? 0, noteDraft })
                }
              />
              <div className="drawer-meta-grid">
                {detail.detectedCwd && (
                  <div>
                    <span className="meta-k">{td.directory}</span> <code>{detail.detectedCwd}</code>
                  </div>
                )}
                {detail.gitBranch && (
                  <div>
                    <span className="meta-k">{td.branch}</span> <code>{detail.gitBranch}</code>
                  </div>
                )}
                {detail.gitRemote && (
                  <div>
                    <span className="meta-k">{td.remote}</span> <code>{detail.gitRemote}</code>
                  </div>
                )}
                <div className="drawer-controls-row">
                  <label>
                    {td.projectOverride}
                    <AssignmentPicker
                      options={assignmentOptions(projects)}
                      value={String(detail.slice.projectOverrideId ?? "")}
                      title={td.projectOverride}
                      actions={[["", td.followSession]]}
                      onChange={(v) =>
                        void onAssignSliceOnly(detail.slice.id, v ? Number(v) : null)
                      }
                    />
                  </label>
                  <label>
                    {td.ignoreState}
                    <select
                      value={detail.slice.ignoreState}
                      onChange={(e) =>
                        void onSetSliceIgnoreState(
                          detail.slice.id,
                          e.target.value as "inherit" | "ignored" | "included",
                        )
                      }
                    >
                      <option value="inherit">{td.inheritSession}</option>
                      <option value="included">{td.include}</option>
                      <option value="ignored">{td.ignore}</option>
                    </select>
                  </label>
                </div>
              </div>

              <div className="note-editor">
                <input
                  type="text"
                  placeholder={td.notePlaceholder}
                  value={noteDraft}
                  onChange={(e) => setNoteDraft(e.target.value)}
                />
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() =>
                    void onSaveNote(detail.slice.sessionId, noteDraft || null)
                  }
                >
                  {td.saveNote}
                </button>
              </div>

              {detail.filesModified.length > 0 && (
                <details className="files-collapse">
                  <summary>
                    {td.modifiedFiles(detail.filesModified.length)}
                  </summary>
                  <ul className="files-list">
                    {detail.filesModified.map((f) => (
                      <li key={f}>
                        <code>{f}</code>
                      </li>
                    ))}
                  </ul>
                </details>
              )}

              <div className="digest-box">
                <div className="digest-box-header">
                  <h4>{td.digest}</h4>
                  <button
                    type="button"
                    className="btn btn-secondary btn-xs"
                    title={detail.digest ? td.refreshDigest(currentModel) : td.generateDigest}
                    disabled={digesting}
                    onClick={() => void onDigestSlice(detail.slice.id)}
                  >
                    {digesting
                      ? td.summarizing
                      : detail.digest
                        ? td.refreshDigest(currentModel)
                        : td.generateDigest}
                  </button>
                </div>
                {detail.digest && (
                  <DigestModel
                    detail={detail}
                    currentModel={currentModel}
                    texts={td}
                  />
                )}
                {!detail.digest ? (
                  <div className="muted-line">{td.noDigest}</div>
                ) : detail.digest.kind === "raw" ? (
                  <pre className="raw-digest">{detail.digest.text}</pre>
                ) : (
                  <div className="digest-summary">
                    <div>
                      <strong>{td.goal}</strong> {detail.digest.goal}
                    </div>
                    {(
                      [
                        [td.decisions, detail.digest.decisions],
                        [td.findings, detail.digest.findings],
                        [td.changes, detail.digest.changes],
                      ] as const
                    ).map(
                      ([label, points]) =>
                        points.length > 0 && (
                          <div key={label}>
                            <strong>{label}</strong>
                            <ul>
                              {points.map((c, i) => (
                                <li key={i}>
                                  {c.text}{" "}
                                  {c.turns.map((t) => (
                                    <button
                                      key={t}
                                      type="button"
                                      className="anchor-chip"
                                      onClick={() => onJumpToTurn(t)}
                                    >
                                      T{t}
                                    </button>
                                  ))}
                                </li>
                              ))}
                            </ul>
                          </div>
                        ),
                    )}
                    <div className="muted-line">
                      {td.outcome(detail.digest.outcome)}
                      {detail.digest.open_items.length > 0 &&
                        td.open(detail.digest.open_items.join("; "))}
                    </div>
                  </div>
                )}
              </div>

              <div className="turns-section">
                <div className="turns-section-header">
                  <h4>{td.turns(detail.turns.length)}</h4>
                  <TurnViewPills value={turnView} onChange={setTurnView} />
                </div>
                {detail.turns.map((turn) => (
                  <TurnItemCard
                    key={turn.turnIndex}
                    turn={turn}
                    highlighted={highlightTurn === turn.turnIndex}
                    view={turnView}
                    turnRef={(el) => {
                      turnRefs.current.set(turn.turnIndex, el);
                    }}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      </aside>
    </div>
  );
}
