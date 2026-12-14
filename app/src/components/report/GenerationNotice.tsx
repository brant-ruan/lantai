// The banner above a report that was just generated with something worked around: failed
// digests (each session one click away), unclustered projects, a repaired structure, and the
// technical lines folded under Details.

import { useDirectory } from "../project/Directory";
import { useState } from "react";
import type { ReportWarning } from "../../types";
import { useT } from "../../i18n";
import { summarizeWarnings } from "./generationWarnings";

interface GenerationNoticeProps {
  warnings: ReportWarning[];
  onOpenSlice: (sliceId: number) => void;
  onDismiss: () => void;
}

export function GenerationNotice({ warnings, onOpenSlice, onDismiss }: GenerationNoticeProps) {
  const tr = useT();
  const t = tr.report.generationNotice;
  const [showDetails, setShowDetails] = useState(false);
  const tree = useDirectory();
  const summary = summarizeWarnings(
    warnings.map((w) => ("project" in w ? { ...w, project: tree.display(w.project) } : w)),
  );
  if (!summary) return null;

  return (
    <div className="banner banner-warn generation-notice">
      <div className="generation-notice-body">
        {summary.failedSlices.length > 0 && (
          <div className="generation-notice-line">
            <span>{t.digestFailed(summary.failedSlices.length)}</span>
            <span className="rollup-date-pills">
              {summary.failedSlices.map((id) => (
                <button
                  key={id}
                  type="button"
                  className="date-chip"
                  title={t.openSession(id)}
                  onClick={() => onOpenSlice(id)}
                >
                  S{id}
                </button>
              ))}
            </span>
          </div>
        )}
        {summary.unclusteredProjects.length > 0 && (
          <div className="generation-notice-line">
            {t.unclustered(summary.unclusteredProjects.join(tr.meta.listSeparator))}
          </div>
        )}
        {summary.structureRepaired && (
          <div className="generation-notice-line">{t.structureRepaired}</div>
        )}
        {showDetails && (
          <ul className="generation-notice-details">
            {summary.details.map((line, i) => (
              <li key={i}>{line}</li>
            ))}
          </ul>
        )}
      </div>
      <div className="banner-actions">
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          onClick={() => setShowDetails(!showDetails)}
        >
          {showDetails ? t.hideDetails : t.showDetails}
        </button>
        <button type="button" className="btn btn-secondary btn-xs" onClick={onDismiss}>
          {t.dismiss}
        </button>
      </div>
    </div>
  );
}
