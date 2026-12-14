// A report's version history: two versions side by side, each with its prompt and, for an older
// one, Set as current. Shared by the period reports and the year in review.

import { useDirectory } from "../project/Directory";
import { useState } from "react";
import { formatDateTime, useLanguage } from "../../i18n";
import { writerName } from "../../modelName";
import type { ReportVersion } from "../../types";

interface VersionHistoryProps {
  /** Oldest first. */
  versions: ReportVersion[];
  onBack: () => void;
  onRestore: (versionId: number) => void;
}

export function VersionHistory({ versions, onBack, onRestore }: VersionHistoryProps) {
  const { lang, t: tr } = useLanguage();
  const t = tr.report;
  const tree = useDirectory();
  // The versions picked; null (or an id no longer listed) means the default pair, the latest
  // against the one before it.
  const [leftId, setLeftId] = useState<number | null>(null);
  const [rightId, setRightId] = useState<number | null>(null);
  const [snapshot, setSnapshot] = useState<string | null>(null);
  const left =
    versions.find((v) => v.id === leftId) ?? versions[versions.length - 2] ?? versions[0] ?? null;
  const right = versions.find((v) => v.id === rightId) ?? versions[versions.length - 1] ?? null;

  // A version as listed: number, when it was saved, origin, prompt, language and its writers.
  const label = (v: ReportVersion) =>
    [
      `v${v.number}`,
      formatDateTime(lang, v.createdAt),
      t.origins[v.origin] ?? v.origin,
      v.promptName ?? "-",
      v.language,
      ...(v.writers.length > 0
        ? [v.writers.map((w) => writerName(w, t.unrecordedModel)).join(" + ")]
        : []),
    ].join(" · ");

  const picker = (value: ReportVersion | null, onPick: (id: number) => void) => (
    <select value={value?.id ?? ""} onChange={(e) => onPick(Number(e.target.value))}>
      {versions.map((v) => (
        <option key={v.id} value={v.id}>
          {label(v)}
        </option>
      ))}
    </select>
  );

  return (
    <div className="compare-wrap">
      <div className="compare-controls">
        <button type="button" className="btn btn-ghost btn-xs" onClick={onBack}>
          {t.back}
        </button>
        <label>
          {t.left}
          {picker(left, setLeftId)}
        </label>
        <label>
          {t.right}
          {picker(right, setRightId)}
        </label>
      </div>
      <div className="compare-grid">
        {[left, right].map((v, idx) =>
          v ? (
            <div key={`${v.id}-${idx}`} className="compare-col">
              <div className="compare-col-head">
                <span>
                  {label(v)}
                  {v.engine ? "" : ` · ${t.manual}`}
                </span>
                <div className="toolbar-actions">
                  {v.promptSnapshot && (
                    <button
                      type="button"
                      className="btn btn-ghost btn-xs"
                      onClick={() => setSnapshot(v.promptSnapshot)}
                    >
                      {t.prompt}
                    </button>
                  )}
                  {!v.isCurrent && (
                    <button
                      type="button"
                      className="btn btn-secondary btn-xs"
                      onClick={() => onRestore(v.id)}
                    >
                      {t.setCurrent}
                    </button>
                  )}
                </div>
              </div>
              <pre className="compare-text">{tree.markdown(v.markdown)}</pre>
            </div>
          ) : null,
        )}
      </div>
      {snapshot && (
        <div className="snapshot-box">
          <div className="compare-col-head">
            <span>{t.promptSnapshot}</span>
            <button type="button" className="btn btn-ghost btn-xs" onClick={() => setSnapshot(null)}>
              {tr.common.close}
            </button>
          </div>
          <pre className="compare-text">{snapshot}</pre>
        </div>
      )}
    </div>
  );
}
