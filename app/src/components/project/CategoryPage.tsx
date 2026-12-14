// Lightweight navigation into the active projects of one category.
import { useT } from "../../i18n";
import { label } from "../../projectTree";
import type { Category } from "../../types";
import { useDirectory } from "./Directory";
export function CategoryPage({
  category,
  onSelect,
}: {
  category: Category;
  onSelect: (id: number) => void;
}) {
  const d = useDirectory(),
    t = useT().tree;
  const members = d.projects.filter((p) => !p.archived && p.categoryId === category.id);
  return (
    <section className="panel category-page">
      <header>
        <h1 className="report-doc-title">{label(category)}</h1>
        <button
          type="button"
          className="btn btn-secondary"
          onClick={() => d.edit({ kind: "project", categoryId: category.id })}
        >
          ＋ {t.newProject}
        </button>
      </header>
      {!members.length && <div className="empty-state">{t.empty}</div>}
      {members.map((p) => (
        <button key={p.id} type="button" className="category-member" onClick={() => onSelect(p.id)}>
          <strong>{label(p)}</strong>
          {p.description && <span>{p.description}</span>}
          <span className="muted-line">{t.detail(p.slices, p.suggested)}</span>
        </button>
      ))}
    </section>
  );
}
