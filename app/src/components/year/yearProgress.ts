// How far a year-in-review generation has come, counted from its progress events: one step per
// project reviewed, then one for writing the year. Pure, so it can be tested.

import type { ReportProgress } from "../../types";

export interface Steps {
  done: number;
  total: number;
}

/** The steps after `event`, from the steps before it (`null` before the first count). */
export function advanceSteps(steps: Steps | null, event: ReportProgress): Steps | null {
  switch (event.stage) {
    case "reviewingProjects":
      return { done: 0, total: event.count + 1 };
    case "projectReviewed":
      return steps && { ...steps, done: Math.min(steps.done + 1, steps.total - 1) };
    case "writingYear":
      // Update may reuse every review and start here: then writing is the only step.
      return steps ? { ...steps, done: steps.total - 1 } : { done: 0, total: 1 };
    default:
      // Another motto is one request: nothing to count.
      return null;
  }
}
