// Shared project presentation and navigation for all desktop views.
import { createContext, useContext } from "react";
import { directory, label } from "../../projectTree";
import type { Category, ProjectSummary } from "../../types";
import { useT } from "../../i18n";
export type Editor =
  | { kind: "category"; category?: Category }
  | { kind: "delete"; category: Category }
  | { kind: "project"; categoryId?: number }
  | { kind: "move" | "edit"; project: ProjectSummary };
export const Directory = createContext({
  ...directory([], []),
  expanded: (_id: number): boolean => false,
  toggle: (_id: number, _value: boolean) => {},
  target: null as number | null,
  revealed: () => {},
  selected: null as number | null,
  open: (_id: number, _expand?: boolean) => {},
  edit: (_editor: Editor) => {},
  refresh: () => {},
  change: (_action: () => Promise<unknown>) => {},
});
export const useDirectory = () => useContext(Directory);
export function ProjectOptions({ items }: { items: { id: number; name: string }[] }) {
  const d = useDirectory(),
    t = useT().tree;
  return (
    <>
      {d.groups(items).map((g) => {
        const options = g.items.map((p) => (
          <option key={p.id} value={p.id}>
            {d.display(p.name)}
          </option>
        ));
        return d.categories.length ? (
          <optgroup key={g.category?.id ?? 0} label={g.category ? label(g.category) : t.other}>
            {options}
          </optgroup>
        ) : (
          options
        );
      })}
    </>
  );
}
export function ProjectName({ name }: { name: string }) {
  return <>{useDirectory().display(name)}</>;
}
