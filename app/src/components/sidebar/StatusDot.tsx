// Report status dot of a period row: pulses while its report is being generated and turns into
// a small refresh arrow, in the same status colour, while the report is out of date.

import { useT } from "../../i18n";
import type { GenStage } from "../../types";

export function StatusDot({
  generating,
  reportStatus,
  stale = false,
}: {
  generating: GenStage | undefined;
  reportStatus: string | null;
  stale?: boolean;
}) {
  const t = useT();
  if (generating) {
    return (
      <span
        className={`status-dot generating ${generating}`}
        title={t.common.generating(generating)}
      />
    );
  }
  const status = t.common.reportStatus(reportStatus);
  if (stale && reportStatus !== null) {
    return (
      <svg
        className={`status-stale ${reportStatus}`}
        viewBox="0 0 24 24"
        role="img"
        aria-label={t.common.staleReport(status)}
      >
        <title>{t.common.staleReport(status)}</title>
        <path d="M21 12a9 9 0 1 1-2.64-6.36L21 8" />
        <path d="M21 3v5h-5" />
      </svg>
    );
  }
  return <span className={`status-dot ${reportStatus ?? "none"}`} title={status} />;
}
