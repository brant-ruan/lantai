// WebKit pointer drag with explicit destinations for empty and folded groups.
import { useEffect, useRef, useState, type MouseEvent } from "react";
import { api } from "../../api";
import { dropTarget, insertBefore, type TreeRow } from "../../projectTree";
import { useDirectory } from "../project/Directory";

export function useTreeDrag(rows: TreeRow[], expand: (id: number) => void) {
  const d = useDirectory();
  const list = useRef<HTMLDivElement>(null);
  const [source, start] = useState<{ row: TreeRow; x: number; y: number } | null>(null);
  const [dragging, setDragging] = useState(false);
  const [mark, setMark] = useState<{ index: number; style: string } | null>(null);
  const active = useRef(false);
  const current = useRef({ rows, d, expand });
  current.current = { rows, d, expand };
  useEffect(() => {
    if (!source) return;
    let timer: number | undefined, hover: number | undefined;
    const hit = (e: globalThis.MouseEvent) => {
      const { rows } = current.current;
      const box = list.current?.getBoundingClientRect();
      if (
        !box ||
        e.clientX < box.left ||
        e.clientX > box.right ||
        e.clientY < box.top ||
        e.clientY > box.bottom
      )
        return null;
      const nodes = Array.from(list.current!.querySelectorAll<HTMLElement>("[data-tree-row]"));
      const index = nodes.findIndex((n) => {
        const r = n.getBoundingClientRect();
        return e.clientY >= r.top - 2 && e.clientY <= r.bottom + 2;
      });
      if (index < 0) return null;
      const target = rows[index];
      if (!target) return null;
      const r = nodes[index].getBoundingClientRect();
      const drop = dropTarget(rows, source.row, index, e.clientY > r.top + r.height / 2);
      return drop && { ...drop, index };
    };
    const move = (e: globalThis.MouseEvent) => {
      if (!active.current && Math.hypot(e.clientX - source.x, e.clientY - source.y) < 4) return;
      if (!active.current) {
        active.current = true;
        setDragging(true);
      }
      const drop = hit(e);
      setMark(drop ? { index: drop.index, style: drop.mark } : null);
      const id = drop?.mark === "inside" ? (drop.parent ?? undefined) : undefined;
      if (id !== hover) {
        clearTimeout(timer);
        hover = id;
        if (id !== undefined) timer = window.setTimeout(() => current.current.expand(id), 500);
      }
      const box = list.current?.getBoundingClientRect();
      if (box && e.clientY >= box.top && e.clientY <= box.bottom)
        list.current?.scrollBy(
          0,
          e.clientY < box.top + 20 ? -12 : e.clientY > box.bottom - 20 ? 12 : 0,
        );
    };
    const cancel = () => {
      start(null);
      setDragging(false);
      setMark(null);
    };
    const up = (e: globalThis.MouseEvent) => {
      cancel();
      if (!active.current) return;
      const drop = hit(e);
      if (!drop) return;
      const { d } = current.current;
      const { id, kind, archived } = source.row;
      if (kind === "category")
        d.change(() =>
          api.reorderCategories(
            insertBefore(
              d.categories.map((c) => c.id),
              id,
              drop.before,
            ),
          ),
        );
      else
        d.change(() =>
          api.reorderProjects(
            insertBefore(
              d.projects.map((p) => p.id),
              id,
              drop.before,
            ),
            archived ? undefined : [id, drop.parent],
          ),
        );
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
    window.addEventListener("blur", cancel);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
      window.removeEventListener("blur", cancel);
    };
  }, [source]);
  return {
    list,
    mark,
    dragging:
      dragging &&
      !!source &&
      source.row.kind === "project" &&
      !source.row.archived &&
      source.row.parent !== null,
    down: (e: MouseEvent, row: TreeRow) => {
      active.current = false;
      if (e.button === 0 && row.kind !== "root") start({ row, x: e.clientX, y: e.clientY });
    },
    click: (fn: () => void) => {
      if (!active.current) fn();
      active.current = false;
    },
  };
}
