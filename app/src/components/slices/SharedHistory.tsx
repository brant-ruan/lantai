// Source links are session-wide. A source spanning several days has one row per day.
import { useT } from "../../i18n";
import type { SharedSource } from "../../types";

export function SharedHistory({ sources, onFollow, error }: {
  sources: SharedSource[];
  onFollow: (source: SharedSource, index: number) => void;
  error: boolean;
}) {
  const td = useT().drawer;
  if (!sources.length) return null;

  return (
    <section className="shared-history">
      <h4>{td.sharedHistory}</h4>
      {sources.map((source) => {
        const links = (indices: number[], label: string) => indices.length > 0 && (
          <div className="shared-links">
            <span className="meta-k">{label}</span>
            {[...new Set(indices)].map((index) => (
              <button
                type="button"
                className="anchor-chip"
                key={index}
                aria-label={td.sourceTurn(source.sliceId, index)}
                onClick={() => onFollow(source, index)}
              >
                T{index}
              </button>
            ))}
          </div>
        );
        return (
          <div key={source.sliceId} className="shared-source">
            <div className="muted-line">
              S{source.sliceId} · {source.date} {source.start}
              {source.projectName && ` · ${source.projectName}`}
            </div>
            <button
              type="button"
              className="shared-title"
              title={td.sourceTitle}
              onClick={() => onFollow(source, source.turns[0] ?? source.snapshots[0])}
            >
              {source.title || td.sourceTitle} ↗
            </button>
            {links(source.turns, td.sharedTurns(source.turns.length))}
            {links(source.snapshots, td.sharedSnapshots(source.snapshots.length))}
          </div>
        );
      })}
      {error && <div role="alert">{td.sourceUnavailable}</div>}
    </section>
  );
}
