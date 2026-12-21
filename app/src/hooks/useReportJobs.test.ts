// A progress event changes the sidebar only when a job enters a different stage.
import { expect, it } from "vitest";
import { withJobStage } from "./useReportJobs";

it("shares unchanged stages and preserves parallel jobs and early progress", () => {
  const jobs = withJobStage({}, "a", "stage1");
  expect(withJobStage(jobs, "a", "stage1")).toBe(jobs);
  const both = withJobStage(jobs, "b", "stage2", true);
  expect(withJobStage(both, "b", "stage1", true)).toBe(both);
  expect(withJobStage(both, "a", "stage2")).toEqual({ a: "stage2", b: "stage2" });
  expect(both).toEqual({ a: "stage1", b: "stage2" });
});
