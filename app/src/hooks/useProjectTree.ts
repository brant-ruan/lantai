// Preserve disclosure across view changes. Only explicit navigation reveals a parent.
import { useMemo, useState } from "react";
import { directory } from "../projectTree";
import type { ProjectsOverview } from "../types";
import type { Editor } from "../components/project/Directory";
import { readItem, storeItem } from "../storage";

const key = (id: number) =>
  id === 0 ? "lantai.sidebar.archivedOpen" : "lantai.sidebar.category." + id;

export function useProjectTree(overview: ProjectsOverview | null) {
  const [categoryId, setCategoryId] = useState<number | null>(null);
  const [editor, edit] = useState<Editor | null>(null);
  const [open, setOpen] = useState<Record<number, boolean>>({});
  const [target, reveal] = useState<number | null>(null);
  const tree = useMemo(
    () => directory(overview?.categories ?? [], overview?.projects ?? []),
    [overview],
  );
  const category = tree.categories.find((c) => c.id === categoryId);
  const expanded = (id: number) =>
    open[id] ?? (id === 0 ? readItem(key(id)) === "1" : readItem(key(id)) !== "0");
  const toggle = (id: number, value: boolean) => {
    storeItem(key(id), value ? "1" : "0");
    setOpen((prev) => ({ ...prev, [id]: value }));
  };
  const openCategory = (id: number, expand = true) => {
    setCategoryId(id);
    if (expand) toggle(id, true);
    reveal(null);
  };
  const openProject = (id: number) => {
    setCategoryId(null);
    reveal(id);
  };
  return {
    tree,
    category,
    editor,
    edit,
    openCategory,
    openProject,
    expanded,
    toggle,
    target,
    reveal,
  };
}
