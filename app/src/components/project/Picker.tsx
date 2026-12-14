// Searchable pickers escape clipping in scrollable lists and modal forms.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n";
import { label } from "../../projectTree";
import { useDirectory } from "./Directory";

export function Picker({
  title,
  button,
  iconOnly,
  disabled,
  children,
}: {
  title: string;
  button: ReactNode;
  iconOnly?: boolean;
  disabled?: boolean;
  children: (close: () => void) => ReactNode;
}) {
  const [box, setBox] = useState<DOMRect | null>(null);
  const ref = useRef<HTMLButtonElement>(null);
  const close = () => {
    setBox(null);
    ref.current?.focus({ preventScroll: true });
  };
  useEffect(() => {
    if (!box) return;
    const key = (ev: KeyboardEvent) => {
      if (ev.key === "Escape" && !ev.isComposing) {
        ev.stopImmediatePropagation();
        ev.preventDefault();
        setBox(null);
        ref.current?.focus();
      }
    };
    document.addEventListener("keydown", key, true);
    return () => document.removeEventListener("keydown", key, true);
  }, [box]);
  return (
    <>
      <button
        type="button"
        ref={ref}
        className="btn btn-secondary btn-xs picker-button"
        title={title}
        disabled={disabled}
        aria-expanded={!!box}
        onClick={(e) => setBox(e.currentTarget.getBoundingClientRect())}
      >
        {button}
        {!iconOnly && " ▾"}
      </button>
      {box &&
        createPortal(
          <div
            className="picker-layer"
            onClick={(e) => {
              e.stopPropagation();
              close();
            }}
            onMouseDown={(e) => e.stopPropagation()}
          >
            <div
              className={"context-menu project-picker" + (iconOnly ? " icon-picker" : "")}
              style={{
                left: Math.max(6, Math.min(box.left, innerWidth - (iconOnly ? 330 : 290))),
                top: Math.max(6, Math.min(box.bottom + 4, innerHeight - (iconOnly ? 394 : 328))),
              }}
              onClick={(e) => e.stopPropagation()}
            >
              {children(close)}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
export function ProjectChoices({
  items,
  choose,
  current,
}: {
  items: { id: number; name: string }[];
  choose: (id: number) => void;
  current?: number;
}) {
  const tree = useDirectory(),
    t = useT().tree;
  const [q, set] = useState("");
  const groups = tree.groups(items, q);
  return (
    <>
      <input
        type="search"
        autoFocus
        placeholder={t.search}
        value={q}
        onChange={(e) => set(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            if (groups[0]) choose(groups[0].items[0].id);
          }
        }}
      />
      {groups.map((g) => (
        <div key={g.category?.id ?? 0}>
          {!!tree.categories.length && (
            <div className="dropdown-section-label">{g.category ? label(g.category) : t.other}</div>
          )}
          {g.items.map((p) => (
            <button className="dropdown-item" type="button" key={p.id} onClick={() => choose(p.id)}>
              {p.id === current ? "✓ " : ""}
              {tree.display(p.name)}
            </button>
          ))}
        </div>
      ))}
    </>
  );
}
export function AssignmentPicker({
  items,
  value,
  title,
  actions,
  onChange,
  disabled,
  placeholder,
}: {
  items: { id: number; name: string }[];
  value: string;
  title: string;
  actions: [string, string][];
  onChange: (value: string) => void;
  disabled?: boolean;
  placeholder?: string;
}) {
  const tree = useDirectory(),
    current = items.find((p) => String(p.id) === value);
  const button = current
    ? tree.display(current.name)
    : (actions.find(([v]) => v === value)?.[1] ?? placeholder ?? title);
  return (
    <Picker button={button} title={title} disabled={disabled}>
      {(close) => {
        const choose = (v: string) => {
          close();
          onChange(v);
        };
        return (
          <>
            <ProjectChoices
              current={current?.id}
              items={items}
              choose={(id) => choose(String(id))}
            />
            <div className="dropdown-sep" />
            {actions.map(([v, name]) => (
              <button key={v} type="button" className="dropdown-item" onClick={() => choose(v)}>
                {name}
              </button>
            ))}
          </>
        );
      }}
    </Picker>
  );
}
