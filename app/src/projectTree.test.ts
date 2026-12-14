// Tree labels never change project keys. Drops carry membership as well as ordering.
import { describe, it, expect } from "vitest";
import {
  directory,
  dropTarget,
  insertBefore,
  isEmoji,
  rowKey,
  stepTreeRow,
  type TreeRow,
} from "./projectTree";
const p = {
  name: "Atlas",
  id: 7,
  categoryId: 1,
  icon: "👩‍💻",
  archived: false,
  description: null,
  slices: 0,
  suggested: 0,
  rules: 0,
};
const q = { ...p, id: 9, name: "Notes", categoryId: null, icon: null };
const tree = directory([{ name: "Lab", id: 1, icon: "🔬" }], [p, q]);
describe("project labels", () => {
  it("decorates headings and leaves prose and paths out of copies", () => {
    expect(tree.markdown("# Day\n## Atlas\n- Atlas\n## **Atlas**\n## Notes")).toBe(
      "# Day\n## 👩‍💻 Atlas\n- Atlas\n## 👩‍💻 **Atlas**\n## Notes",
    );
    expect(tree.path("Atlas")).toBe("🔬 Lab / 👩‍💻 Atlas");
    expect(tree.display("Unknown")).toBe("Unknown");
    expect(tree.lookup("atlas")?.name).toBe("Atlas");
  });
  it("filters by category and never offers missing items", () => {
    expect(tree.groups([q, p], "LAB").flatMap((g) => g.items)).toEqual([p]);
    expect(tree.groups([q], "lab")).toEqual([]);
    expect(tree.groups([q, p]).flatMap((g) => g.items)).toEqual([p, q]);
  });
  it("handles joined emoji, flags and keycaps", () => {
    for (const s of ["👩🏽‍💻", "🇫🇷", "1️⃣", "🍐"]) expect(isEmoji(s)).toBe(true);
    for (const s of ["a", "a🍐", "🍐🍊", "1", ""]) expect(isEmoji(s)).toBe(false);
  });
});
describe("project moves", () => {
  const rows: TreeRow[] = [
    { kind: "category", id: 1, parent: null },
    { kind: "project", id: 7, parent: 1 },
    { kind: "category", id: 2, parent: null },
    { kind: "project", id: 9, parent: null },
    { kind: "root", id: 0, parent: null },
    { kind: "project", id: 10, parent: null, archived: true },
  ];
  it("moves into a folded or empty category and back to the root", () => {
    expect(dropTarget(rows, rows[1], 2, false)).toMatchObject({ parent: 2, mark: "inside" });
    expect(dropTarget(rows, rows[1], 4, false)).toMatchObject({ parent: null, mark: "inside" });
    expect(dropTarget(rows, rows[3], 1, false)).toMatchObject({ parent: 1, before: 7 });
    expect(dropTarget(rows, rows[1], 5, false)).toBeNull();
  });
  it("keeps categories at the root and preserves siblings", () => {
    expect(dropTarget(rows, rows[0], 1, true)).toBeNull();
    expect(dropTarget(rows, rows[2], 0, false)?.before).toBe(1);
    expect(insertBefore([1, 2, 3], 3, 1)).toEqual([3, 1, 2]);
    expect(insertBefore([1, 2, 3], 1, 3)).toEqual([2, 1, 3]);
    expect(insertBefore([1, 2, 3], 1)).toEqual([2, 3, 1]);
  });
});
describe("tree keyboard stepping", () => {
  const rows: TreeRow[] = [
    { kind: "category", id: 1, parent: null },
    { kind: "project", id: 7, parent: 1 },
    { kind: "category", id: 2, parent: null },
    { kind: "project", id: 9, parent: null },
    { kind: "root", id: 0, parent: null },
    { kind: "project", id: 10, parent: null, archived: true },
  ];
  it("steps across categories and projects, skips root, and clamps at ends", () => {
    expect(stepTreeRow(rows, "c1", null, -1)).toBeNull();
    expect(stepTreeRow(rows, "c1", null, 1)).toEqual(rows[1]);
    expect(stepTreeRow(rows, "p7", null, 1)).toEqual(rows[2]);
    expect(stepTreeRow(rows, "p9", null, 1)).toEqual(rows[5]);
    expect(stepTreeRow(rows, "p10", null, -1)).toEqual(rows[3]);
    expect(stepTreeRow(rows, "p10", null, 1)).toBeNull();
  });
  it("falls back to a folded parent or the list ends when nothing is selected", () => {
    expect(stepTreeRow(rows, "p99", "c2", 1)).toEqual(rows[3]);
    expect(stepTreeRow(rows, "p99", "c2", -1)).toEqual(rows[1]);
    expect(stepTreeRow(rows, null, null, 1)).toEqual(rows[0]);
    expect(stepTreeRow(rows, null, null, -1)).toEqual(rows[5]);
    expect(stepTreeRow([{ kind: "root", id: 0, parent: null }], null, null, 1)).toBeNull();
    expect(rowKey(rows[0])).toBe("c1");
    expect(rowKey(rows[1])).toBe("p7");
  });
});
