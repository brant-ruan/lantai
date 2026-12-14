// Tree order, display labels and emoji validation. Raw names remain report keys.
import type { Category, ProjectSummary } from "./types";
export const label = (p: { name: string; icon?: string | null }) =>
  p.icon ? p.icon + " " + p.name : p.name;
export function directory(categories: Category[], projects: ProjectSummary[]) {
  const byId = new Map(projects.map((p) => [p.id, p]));
  const byName = new Map(projects.map((p) => [p.name.toLowerCase(), p]));
  const byCategory = new Map(categories.map((c) => [c.id, c]));
  const category = (p: { id: number }) => byCategory.get(byId.get(p.id)?.categoryId ?? 0);
  const lookup = (name: string) => byName.get(name.toLowerCase());
  const display = (name: string) => {
    const p = lookup(name);
    return p ? label(p) : name;
  };
  const path = (name: string) => {
    const p = lookup(name);
    const c = p && category(p);
    return c ? label(c) + " / " + display(name) : display(name);
  };
  const headingProject = (name: string) => lookup(name.replace(/\*\*/g, "").trim());
  const heading = (name: string) => {
    const p = headingProject(name);
    return p?.icon ? p.icon + " " + name : name;
  };
  const markdown = (text: string) =>
    text.replace(/^(## )(.+)$/gm, (_line, prefix, h) => {
      return prefix + heading(h);
    });
  function groups<T extends { id: number; name: string }>(items: T[], query = "") {
    const q = query.trim().toLowerCase();
    const buckets = new Map<Category | undefined, T[]>();
    for (const p of items) {
      if (q && !path(p.name).toLowerCase().includes(q)) continue;
      const c = category(p);
      const bucket = buckets.get(c);
      if (bucket) bucket.push(p);
      else buckets.set(c, [p]);
    }
    return [...categories, undefined].flatMap((category) => {
      const group = buckets.get(category);
      return group ? [{ category, items: group }] : [];
    });
  }
  return {
    categories,
    projects,
    category,
    display,
    path,
    headingProject,
    heading,
    markdown,
    groups,
    lookup,
  };
}
export function insertBefore(ids: number[], id: number, before?: number) {
  if (before === id) return ids;
  const rest = ids.filter((i) => i !== id);
  const i = before === undefined ? -1 : rest.indexOf(before);
  rest.splice(i < 0 ? rest.length : i, 0, id);
  return rest;
}
export function isEmoji(s: string) {
  return (
    [...new Intl.Segmenter().segment(s)].length === 1 &&
    /\p{Extended_Pictographic}|\p{Regional_Indicator}|\u20e3/u.test(s)
  );
}

export type TreeRow = {
  kind: "category" | "project" | "root";
  id: number;
  parent: number | null;
  archived?: boolean;
};
export const rowKey = (row: TreeRow) =>
  (row.kind === "category" ? "c" : row.kind === "project" ? "p" : "root") + row.id;
export function stepTreeRow(
  rows: TreeRow[],
  currentKey: string | null,
  fallbackParentKey: string | null,
  delta: 1 | -1,
): TreeRow | null {
  const navigable = rows.filter((r) => r.kind !== "root");
  if (navigable.length === 0) return null;
  const at = currentKey ? navigable.findIndex((r) => rowKey(r) === currentKey) : -1;
  if (at >= 0) return navigable[at + delta] ?? null;
  const parentAt = fallbackParentKey
    ? navigable.findIndex((r) => rowKey(r) === fallbackParentKey)
    : -1;
  if (parentAt >= 0) return navigable[parentAt + delta] ?? null;
  return delta === 1 ? navigable[0] : navigable[navigable.length - 1];
}
export function dropTarget(rows: TreeRow[], source: TreeRow, index: number, lower: boolean) {
  const target = rows[index];
  if (
    !target ||
    (source.kind === target.kind && source.id === target.id) ||
    !!source.archived !== !!target.archived
  )
    return null;
  if (source.kind === "category") {
    if (target.kind !== "category") return null;
    const next = rows.slice(index + 1).find((r) => r.kind === "category");
    return { before: lower ? next?.id : target.id, parent: null, mark: lower ? "after" : "before" };
  }
  if (target.kind !== "project")
    return {
      before: undefined,
      parent: target.kind === "category" ? target.id : null,
      mark: "inside",
    };
  const next = rows.slice(index + 1).find((r) => r.kind === "project");
  return {
    before: lower ? next?.id : target.id,
    parent: target.parent,
    mark: lower ? "after" : "before",
  };
}
