// What the reader needs to know about a generation that degraded along the way: which sessions
// fell back to raw records, which projects were not clustered, whether the structure was
// repaired, and the technical lines behind them. Pure; the banner words it.

import type { ReportWarning } from "../../types";

export interface WarningSummary {
  /** Slices whose digest failed, in the order reported, without repeats. */
  failedSlices: number[];
  /** Projects whose clustering failed (on the day or on any day of the week), without repeats. */
  unclusteredProjects: string[];
  structureRepaired: boolean;
  /** One technical line per warning shown, for the folded details. */
  details: string[];
}

/**
 * The summary of the warnings worth showing above a report, or null when there is none.
 * An update that wrote the whole report and weeks (months) left out of a month (quarter) are
 * not shown here:
 * the first changes nothing for the reader, the second has its own banner.
 */
export function summarizeWarnings(warnings: ReportWarning[]): WarningSummary | null {
  const summary: WarningSummary = {
    failedSlices: [],
    unclusteredProjects: [],
    structureRepaired: false,
    details: [],
  };
  for (const w of warnings) {
    switch (w.kind) {
      case "digestFailed":
        if (!summary.failedSlices.includes(w.sliceId)) summary.failedSlices.push(w.sliceId);
        summary.details.push(`S${w.sliceId}: ${w.error}`);
        break;
      case "clusteringFailed":
      case "dayClusteringFailed":
        if (!summary.unclusteredProjects.includes(w.project)) {
          summary.unclusteredProjects.push(w.project);
        }
        summary.details.push(`${w.project}: ${w.error}`);
        break;
      case "structureRepaired":
        summary.structureRepaired = true;
        summary.details.push(...w.errors);
        break;
      case "noPreviousVersion":
      case "weeksWithoutReport":
      case "monthsWithoutReport":
        break;
    }
  }
  const shown =
    summary.failedSlices.length > 0 ||
    summary.unclusteredProjects.length > 0 ||
    summary.structureRepaired;
  return shown ? summary : null;
}
