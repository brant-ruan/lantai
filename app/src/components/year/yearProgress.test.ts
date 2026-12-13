import { describe, expect, it } from "vitest";
import { advanceSteps, type Steps } from "./yearProgress";
import type { ReportProgress } from "../../types";

const run = (events: ReportProgress[]) =>
  events.reduce<Steps | null>((s, e) => advanceSteps(s, e), null);

describe("advanceSteps", () => {
  it("counts each reviewed project, then writing the year", () => {
    const reviewing: ReportProgress = { stage: "reviewingProjects", count: 3, concurrency: 2 };
    const reviewed: ReportProgress = { stage: "projectReviewed", project: "app", ok: true };
    expect(run([reviewing])).toEqual({ done: 0, total: 4 });
    expect(run([reviewing, reviewed, reviewed])).toEqual({ done: 2, total: 4 });
    expect(run([reviewing, reviewed, { stage: "writingYear", projects: 3 }])).toEqual({
      done: 3,
      total: 4,
    });
  });

  it("treats an update that reuses every review as a single step", () => {
    expect(run([{ stage: "writingYear", projects: 5 }])).toEqual({ done: 0, total: 1 });
  });

  it("knows nothing about a job joined halfway, or about a motto", () => {
    expect(run([{ stage: "projectReviewed", project: "app", ok: true }])).toBeNull();
    expect(run([{ stage: "writingMotto" }])).toBeNull();
  });
});
