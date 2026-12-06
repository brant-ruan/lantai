// Settings > Appearance: choosing the colour theme. One compact row per theme family, with its
// light and dark members side by side, so the list stays short as themes are added.

import { THEMES, themeFamilies, type ThemeMeta } from "../../themes";
import { useT } from "../../i18n";
import type { ThemeId } from "../../types";

const FAMILIES = themeFamilies(THEMES);

function SwatchHalf({ theme }: { theme: ThemeMeta | null }) {
  if (!theme) return null;
  const [bg, , accent] = theme.swatches;
  return (
    <span
      className="theme-family-half"
      style={{
        backgroundColor: bg,
        backgroundImage: theme.camo ? `var(--camo-${theme.id}-swatch)` : undefined,
        ["--swatch-accent" as string]: accent,
      }}
    />
  );
}

export function ThemePicker({
  theme,
  onChange,
}: {
  theme: ThemeId;
  onChange: (theme: ThemeId) => void;
}) {
  const t = useT().settings;
  const current = THEMES.find((th) => th.id === theme);

  const modeButton = (member: ThemeMeta | null, label: string) =>
    member && (
      <button
        type="button"
        className={member.id === theme ? "active" : ""}
        title={`${member.name} · ${t.themeSubtitles[member.id]}`}
        onClick={(e) => {
          e.stopPropagation();
          onChange(member.id);
        }}
      >
        {label}
      </button>
    );

  return (
    <div className="settings-card">
      <div className="settings-card-head">
        <h3>{t.colorTheme}</h3>
      </div>
      <div className="theme-family-list">
        {FAMILIES.map((family) => {
          const active = family.light?.id === theme || family.dark?.id === theme;
          const first = (family.light ?? family.dark)!;
          return (
            <div
              key={family.name}
              className={`theme-family ${active ? "active" : ""}`}
              onClick={() => !active && onChange(first.id)}
            >
              <span className="theme-family-swatch">
                <SwatchHalf theme={family.light} />
                <SwatchHalf theme={family.dark} />
              </span>
              <span className="theme-family-name">{family.name}</span>
              {/* A missing mode keeps its slot outside the control, so buttons line up. */}
              {!family.light && <span className="theme-family-gap" />}
              <span className="theme-family-modes">
                {modeButton(family.light, t.light)}
                {modeButton(family.dark, t.dark)}
              </span>
              {!family.dark && <span className="theme-family-gap" />}
            </div>
          );
        })}
      </div>
      {current && (
        <div className="theme-current">
          {t.currentTheme} <b>{current.name}</b> {t.themeSubtitles[current.id]}
        </div>
      )}
    </div>
  );
}
