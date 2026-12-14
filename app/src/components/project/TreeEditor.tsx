// A single editor for sidebar actions, also opened from settings and category pages.
import { useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../api";
import { label, insertBefore } from "../../projectTree";
import { errorText } from "../../errors";
import { ConfirmModal } from "../ConfirmModal";
import { useDirectory, type Editor } from "./Directory";
import { CategorySelect, EmojiPicker, CommonIcons, rememberIcon } from "./ProjectFields";

export function TreeEditor({
  editor: e,
  close,
  refresh,
  select,
}: {
  editor: Editor;
  close: () => void;
  refresh: () => Promise<void>;
  select: (id: number) => void;
}) {
  const tr = useT(),
    t = tr.tree,
    d = useDirectory();
  const p = "project" in e ? e.project : undefined;
  const c = "category" in e ? e.category : undefined;
  const [name, setName] = useState(p?.name ?? c?.name ?? "");
  const [icon, setIcon] = useState(p?.icon ?? c?.icon ?? null);
  const [category, setCategory] = useState(
    e.kind === "project" ? (e.categoryId ?? null) : (p?.categoryId ?? null),
  );
  const [desc, setDesc] = useState("");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const title = {
    project: t.newProject,
    category: c ? t.edit : t.newCategory,
    delete: t.delete,
    edit: t.editProject,
    move: t.move,
  }[e.kind];
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    try {
      let id: number | undefined, newCategory: number | undefined;
      switch (e.kind) {
        case "delete":
          await api.deleteCategory(e.category.id);
          break;
        case "category":
          newCategory = await api.saveCategory(c?.id ?? null, name.trim(), icon);
          break;
        case "project":
          id = await api.createProject({
            name: name.trim(),
            description: desc.trim() || null,
            categoryId: category,
            icon,
          });
          break;
        case "edit": {
          const trimmed = name.trim();
          if (trimmed !== e.project.name) {
            const other = d.lookup(trimmed);
            if (other && other.id !== e.project.id) {
              throw new Error(tr.projectList.exists(trimmed));
            }
            await api.renameProject(e.project.id, trimmed);
          }
          if (icon !== e.project.icon) {
            await api.setProjectIcon(e.project.id, icon);
          }
          break;
        }

        case "move":
          if (category !== e.project.categoryId)
            await api.reorderProjects(
              insertBefore(
                d.projects.map((p) => p.id),
                e.project.id,
              ),
              [e.project.id, category],
            );
          break;
      }
      if (e.kind !== "delete" && e.kind !== "move") rememberIcon(icon);
      close();

      if (newCategory !== undefined && !c) d.open(newCategory);
      await refresh();
      if (id !== undefined) select(id);
    } catch (err) {
      setError(errorText(err));
      setBusy(false);
    }
  };
  const deleting = e.kind === "delete";
  return (
    <ConfirmModal
      title={title}
      onClose={() => {
        if (!busy) close();
      }}
      actions={
        <>
          <button className="btn btn-ghost" disabled={busy} onClick={close}>
            {tr.common.cancel}
          </button>
          <button
            type="submit"
            form="tree-editor"
            className={deleting ? "btn btn-ghost-danger" : "btn btn-primary"}
            disabled={busy || !name.trim()}
          >
            {deleting
              ? tr.common.delete
              : e.kind === "project" || (!c && e.kind === "category")
                ? tr.common.create
                : tr.common.save}
          </button>
        </>
      }
    >
      <form
        id="tree-editor"
        className="stack"
        onSubmit={(ev) => {
          ev.preventDefault();
          void submit();
        }}
      >
        {deleting ? (
          <>
            <div className="tree-target-pill">{label(e.category)}</div>
            <p>{t.warning}</p>
          </>
        ) : (
          <>
            {e.kind === "move" ? (
              <div className="tree-target-pill">{label(e.project)}</div>
            ) : (
              <>
                <div className="tree-identity">
                  <div className="tree-field">
                    <span>{t.iconLabel}</span>
                    <EmojiPicker value={icon} onChange={setIcon} />
                  </div>
                  <label className="tree-field">
                    <span>{e.kind === "category" ? t.name : tr.sidebar.projectName}</span>
                    <input
                      type="text"
                      autoFocus
                      required
                      placeholder={e.kind === "category" ? t.categoryExample : t.projectExample}
                      value={name}
                      onChange={(ev) => {
                        setName(ev.target.value);
                        setError("");
                      }}
                    />
                  </label>
                </div>
                <CommonIcons value={icon} onChange={setIcon} />
              </>
            )}
            {(e.kind === "project" || e.kind === "move") && (
              <label className="tree-field">
                <span>{t.category}</span>
                <CategorySelect value={category} onChange={setCategory} />
              </label>
            )}
            {e.kind === "project" && (
              <label className="tree-field">
                <span>{tr.sidebar.projectDescription}</span>
                <input type="text" value={desc} onChange={(ev) => setDesc(ev.target.value)} />
              </label>
            )}
          </>
        )}
        {error && <div className="project-rename-error">{error}</div>}
      </form>
    </ConfirmModal>
  );
}
