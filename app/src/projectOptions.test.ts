import { describe, expect, it } from "vitest";
import { assignableProjects, assignmentOptions } from "./projectOptions";

describe("assignableProjects", () => {
  const projects = [
    { id: 1, name: "Active" },
    { id: 2, name: "Archived", archived: true },
    { id: 3, name: "Also active", archived: false },
  ];

  it("leaves archived projects out", () => {
    expect(assignableProjects(projects).map((p) => p.id)).toEqual([1, 3]);
    expect(assignableProjects(projects, null).map((p) => p.id)).toEqual([1, 3]);
  });

  it("keeps an archived project that is already chosen, in its place", () => {
    expect(assignableProjects(projects, 2).map((p) => p.id)).toEqual([1, 2, 3]);
  });
});

it("looks up closed picker labels and preserves only the chosen archive in menu order", () => {
  const projects = [
    { id: 1, name: "Old", archived: true },
    { id: 2, name: "Active" },
    { id: 3, name: "Other", archived: true },
  ];
  const options = assignmentOptions(projects);
  expect(options.current("1")).toBe(projects[0]);
  expect(options.current("2")).toBe(projects[1]);
  for (const action of ["", "__new__", "01", "4"]) expect(options.current(action)).toBeUndefined();
  expect(options.choices(1)).toEqual(projects.slice(0, 2));
  expect(options.choices()).toEqual([projects[1]]);
  expect(options.choices(2)).toEqual([projects[1]]);
});
