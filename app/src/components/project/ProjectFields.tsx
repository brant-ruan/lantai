// Shared category and emoji inputs for project creation and tree editing.
import { SmileIcon } from "./TreeIcons";
import { Picker } from "./Picker";
import { useState } from "react";
import { isImeKey } from "../../dom";
import { useT } from "../../i18n";
import { label, isEmoji } from "../../projectTree";
import { readItem, storeItem } from "../../storage";
import { useDirectory } from "./Directory";

export function CategorySelect({
  value,
  onChange,
}: {
  value: number | null;
  onChange: (id: number | null) => void;
}) {
  const t = useT().tree,
    d = useDirectory();
  return (
    <select
      aria-label={t.category}
      value={value ?? ""}
      onChange={(e) => onChange(Number(e.target.value) || null)}
    >
      <option value="">{t.root}</option>
      {d.categories.map((c) => (
        <option key={c.id} value={c.id}>
          {label(c)}
        </option>
      ))}
    </select>
  );
}

const recentKey = "lantai.emoji.recent";
function recentIcons() {
  return (readItem(recentKey) ?? "").split(" ").filter(isEmoji);
}
function rememberIcon(value: string | null) {
  if (value)
    storeItem(
      recentKey,
      [value, ...recentIcons().filter((x) => x !== value)].slice(0, 8).join(" "),
    );
}

export function CommonIcons({
  value,
  onChange,
}: {
  value: string | null;
  onChange: (icon: string | null) => void;
}) {
  const t = useT().tree;
  const icons = Array.from(
    new Set([...recentIcons(), ...t.choices.split("|").map((item) => item.split(" ")[0])]),
  ).slice(0, 9);
  return (
    <div className="common-icons" role="group" aria-label={t.commonIcons}>
      {icons.map((icon) => (
        <button
          type="button"
          key={icon}
          aria-pressed={value === icon}
          onClick={() => onChange(icon === value ? null : icon)}
        >
          {icon}
        </button>
      ))}
    </div>
  );
}
export { rememberIcon };
export function EmojiPicker({
  value,
  onChange,
}: {
  value: string | null;
  onChange: (icon: string | null) => void;
}) {
  const t = useT().tree;
  const [q, query] = useState("");
  const recent = recentIcons();
  const choose = (v: string | null, close: () => void) => {
    rememberIcon(v);
    onChange(v);
    close();
    query("");
  };
  const buttons = (icons: string[], close: () => void) =>
    icons.map((icon) => (
      <button
        key={icon}
        type="button"
        className="btn btn-ghost"
        onClick={() => choose(icon, close)}
      >
        {icon}
      </button>
    ));
  return (
    <div className="emoji-field">
      <Picker iconOnly title={value ? t.icon : t.chooseIcon} button={value ?? <SmileIcon />}>
        {(close) => (
          <div className="emoji-panel stack">
            <input
              autoFocus
              type="search"
              className="picker-search"
              placeholder={t.emoji}
              value={q}
              onChange={(e) => {
                const s = e.target.value;
                if (isEmoji(s.trim())) choose(s.trim(), close);
                else query(s);
              }}
              onKeyDown={(e) => {
                if (isImeKey(e)) return;
                if (e.key === "Enter") e.preventDefault();
              }}
            />
            {!q && recent.length > 0 && (
              <>
                <small>{t.recent}</small>
                <div className="emoji-grid">{buttons(recent, close)}</div>
              </>
            )}
            <div className="emoji-grid">
              {buttons(
                t.choices
                  .split("|")
                  .filter((item) => item.toLowerCase().includes(q.toLowerCase()))
                  .map((item) => item.split(" ")[0]),
                close,
              )}
            </div>
            <small>{t.more}</small>
            {value && (
              <>
                <div className="dropdown-sep" />
                <button
                  type="button"
                  className="dropdown-item emoji-remove"
                  onClick={() => choose(null, close)}
                >
                  {t.remove}
                </button>
              </>
            )}
          </div>
        )}
      </Picker>
    </div>
  );
}
