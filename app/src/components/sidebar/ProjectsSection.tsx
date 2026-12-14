// Two-level project tree. Count toggles disclosure; clicking a category opens then toggles it.
import { useState, useEffect, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { label, rowKey, stepTreeRow, type TreeRow } from "../../projectTree";
import { useDirectory } from "../project/Directory";
import { useT } from "../../i18n";
import { isTextInput, modalOpen } from "../../dom";
import { arrowStep } from "./listStep";
import { useTreeDrag } from "./useTreeDrag";
import { FoldAllIcon, PlusIcon } from "../icons";
import { TreeIcon } from "../project/TreeIcons";
import { api } from "../../api";

export function ProjectsSection({
  selectedProjectId,
  onSelectProject,
}: {
  selectedProjectId: number | null;
  onSelectProject: (id: number) => void;
}) {
  const tr = useT(),
    t = tr.tree,
    d = useDirectory();
  const [menu, show] = useState<{ row?: TreeRow; x: number; y: number } | null>(null);
  const { expanded, toggle } = d;
  const selected =
    d.selected === null ? d.projects.find((p) => p.id === selectedProjectId) : undefined;
  useEffect(() => {
    if (!menu) return;
    const close = () => show(null);
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", escape);
    window.addEventListener("scroll", close, true);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", escape);
      window.removeEventListener("scroll", close, true);
    };
  }, [menu]);
  const showIcons = d.categories.length > 0 || d.projects.some((p) => p.icon);
  const rows: TreeRow[] = [];
  const members = (id: number | null) =>
    d.projects.filter((p) => !p.archived && p.categoryId === id);
  const append = (id: number | null) =>
    members(id).forEach((p) => rows.push({ kind: "project", id: p.id, parent: id }));
  for (const c of d.categories) {
    rows.push({ kind: "category", id: c.id, parent: null });
    if (expanded(c.id)) append(c.id);
  }
  append(null);
  const archived = d.projects.filter((p) => p.archived);
  const allExpanded = d.categories.length > 0 && d.categories.every((c) => expanded(c.id));
  const drag = useTreeDrag(rows, (id) => toggle(id, true));
  if (drag.dragging && d.categories.length && members(null).length === 0)
    rows.push({ kind: "root", id: 0, parent: null });
  const archivedStart = rows.length;
  if (expanded(0))
    archived.forEach((p) =>
      rows.push({ kind: "project", id: p.id, parent: p.categoryId, archived: true }),
    );
  useEffect(() => {
    if (!selected || selected.id !== d.target) return;
    const parent = selected.archived ? 0 : selected.categoryId;
    if (parent !== null && !expanded(parent)) {
      toggle(parent, true);
      return;
    }
    drag.list.current?.querySelector(".tree-project.active")?.scrollIntoView({ block: "nearest" });
    d.revealed();
  }, [d.target, selected, expanded, toggle, d, drag.list]);
  const onListKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (isTextInput(e.target) || modalOpen()) return;
    const delta = arrowStep(e);
    if (delta !== null) {
      e.preventDefault();
      const currentKey =
        d.selected !== null ? "c" + d.selected : selected ? "p" + selected.id : null;
      const fallbackParentKey =
        d.selected === null && selected && !selected.archived && selected.categoryId !== null
          ? "c" + selected.categoryId
          : null;
      const next = stepTreeRow(rows, currentKey, fallbackParentKey, delta);
      if (!next) return;
      if (next.kind === "category") d.open(next.id, false);
      else onSelectProject(next.id);
      drag.list.current
        ?.querySelector(`[data-tree-key="${rowKey(next)}"]`)
        ?.scrollIntoView({ block: "nearest" });
      return;
    }
    if (
      d.selected !== null &&
      !e.metaKey &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.shiftKey &&
      (e.key === "ArrowRight" || e.key === "ArrowLeft")
    ) {
      const open = e.key === "ArrowRight";
      if (expanded(d.selected) !== open) {
        e.preventDefault();
        toggle(d.selected, open);
      }
    }
  };
  const item = (name: string, action: () => void) => (
    <button
      type="button"
      className="dropdown-item"
      role="menuitem"
      onClick={() => {
        show(null);
        action();
      }}
    >
      {name}
    </button>
  );
  const cat =
    menu?.row?.kind === "category" ? d.categories.find((c) => c.id === menu.row!.id) : undefined;
  const proj =
    menu?.row?.kind === "project" ? d.projects.find((p) => p.id === menu.row!.id) : undefined;
  const render = (r: TreeRow, i: number) => {
    const style = drag.mark?.index === i ? " tree-" + drag.mark.style : "";
    const props = {
      "data-tree-row": true,
      onMouseDown: (e: React.MouseEvent) => drag.down(e, r),
      onContextMenu: (e: React.MouseEvent) => {
        e.preventDefault();
        show({ row: r, x: e.clientX, y: e.clientY });
      },
    };
    if (r.kind === "root")
      return (
        <div key="root" data-tree-row className={"day-row tree-root-drop muted-line" + style}>
          {t.root}
        </div>
      );
    if (r.kind === "category") {
      const c = d.categories.find((c) => c.id === r.id)!;
      const action = expanded(c.id) ? t.fold : t.unfold;
      const count = members(c.id).length;
      return (
        <div
          key={"c" + c.id}
          data-tree-key={rowKey(r)}
          {...props}
          className={
            "day-row tree-category" +
            style +
            (d.selected === c.id ? " active" : "") +
            (!expanded(c.id) && !selected?.archived && selected?.categoryId === c.id
              ? " contains-selection"
              : "")
          }
        >
          <TreeIcon
            icon={c.icon}
            folder
            onClick={() => drag.click(() => d.edit({ kind: "category", category: c }))}
          />
          <button
            type="button"
            className="day-row-date"
            title={label(c)}
            onClick={() =>
              drag.click(() => {
                drag.list.current?.focus({ preventScroll: true });
                d.open(c.id);
              })
            }
          >
            {c.name}
          </button>
          <button
            type="button"
            className="category-count"
            aria-label={`${action} · ${label(c)} (${count})`}
            title={action}
            aria-expanded={expanded(c.id)}
            onClick={() => drag.click(() => toggle(c.id, !expanded(c.id)))}
          >
            <span>{count}</span>
          </button>
        </div>
      );
    }
    const p = d.projects.find((p) => p.id === r.id)!;
    return (
      <div
        key={"p" + p.id}
        data-tree-key={rowKey(r)}
        {...props}
        title={d.path(p.name)}
        className={
          "day-row tree-project" +
          style +
          (p.id === selected?.id ? " active" : "") +
          (r.parent && !r.archived ? " tree-child" : "")
        }
      >
        {showIcons && (
          <TreeIcon
            icon={p.icon}
            onClick={() => drag.click(() => d.edit({ kind: "edit", project: p }))}
          />
        )}
        <button
          type="button"
          className="day-row-date"
          onClick={() =>
            drag.click(() => {
              drag.list.current?.focus({ preventScroll: true });
              onSelectProject(p.id);
            })
          }
        >
          {p.name}
        </button>
        <span className="day-row-meta">{p.slices}</span>
      </div>
    );
  };
  return (
    <div className="sidebar-section days-list-wrap">
      <div className="section-header-row">
        <div className="section-label">{tr.sidebar.projects}</div>
        <div className="section-header-actions">
          {d.categories.length > 0 && (
            <button
              type="button"
              className="btn btn-ghost tree-action"
              aria-label={allExpanded ? t.collapse : t.expand}
              data-tip={allExpanded ? t.collapse : t.expand}
              data-tip-align="end"
              onClick={() => d.categories.forEach((c) => toggle(c.id, !allExpanded))}
            >
              <FoldAllIcon expanded={allExpanded} />
            </button>
          )}
          <button
            type="button"
            className="btn btn-ghost tree-action tree-add"
            aria-label={tr.common.newItem}
            data-tip={tr.common.newItem}
            data-tip-align="end"
            onClick={(e) => {
              const box = e.currentTarget.getBoundingClientRect();
              show({ x: box.right - 165, y: box.bottom });
            }}
          >
            <PlusIcon />
          </button>
        </div>
      </div>
      <div
        className={"days-list project-tree" + (showIcons ? " has-icons" : "")}
        ref={drag.list}
        tabIndex={-1}
        onKeyDown={onListKeyDown}
      >
        {!archivedStart && <div className="muted-line">{tr.projectList.empty}</div>}
        {rows.slice(0, archivedStart).map(render)}
        {archived.length > 0 && (
          <>
            <button
              type="button"
              className="archived-group-toggle"
              aria-expanded={expanded(0)}
              onClick={() => toggle(0, !expanded(0))}
            >
              {tr.projectArchive.group(archived.length)}
            </button>
            {rows.slice(archivedStart).map((r, i) => render(r, i + archivedStart))}
          </>
        )}
      </div>
      {menu &&
        createPortal(
          <div
            className="context-menu"
            role="menu"
            style={{
              left: Math.max(4, Math.min(menu.x, innerWidth - 200)),
              top: Math.max(4, Math.min(menu.y, innerHeight - 200)),
            }}
            onMouseDown={(e) => e.stopPropagation()}
          >
            {cat ? (
              <>
                {item(t.newProject, () => d.edit({ kind: "project", categoryId: cat.id }))}
                {item(t.edit, () => d.edit({ kind: "category", category: cat }))}
                {item(expanded(cat.id) ? t.fold : t.unfold, () =>
                  toggle(cat.id, !expanded(cat.id)),
                )}
                {item(t.delete, () => d.edit({ kind: "delete", category: cat }))}
              </>
            ) : proj ? (
              <>
                {item(t.editProject, () => d.edit({ kind: "edit", project: proj }))}
                {item(t.move, () => d.edit({ kind: "move", project: proj }))}
                {item(proj.archived ? tr.projectArchive.restore : tr.projectArchive.archive, () =>
                  d.change(() => api.setProjectArchived(proj.id, !proj.archived)),
                )}
              </>
            ) : (
              <>
                {item(t.newProject, () =>
                  d.edit({ kind: "project", categoryId: d.selected ?? undefined }),
                )}
                {item(t.newCategory, () => d.edit({ kind: "category" }))}
              </>
            )}
          </div>,
          document.body,
        )}
    </div>
  );
}
