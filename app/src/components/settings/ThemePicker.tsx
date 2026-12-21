// Settings > Appearance: choosing the colour theme and corner style. A mode switch (light, dark, or follow the
// system) applies to every family; below it one tile per family shows a small preview of its
// light and dark members, and choosing a tile picks the family.

import {
  CORNER_OPTIONS, THEMES, THEME_FAMILIES, familyOf,
  type CornerStyle, type ThemeFamily, type ThemeMeta,
} from "../../themes";
import { useT } from "../../i18n";
import type { ThemeId } from "../../types";

type ModeChoice = "light" | "dark" | "system";
const MODE_CHOICES: ModeChoice[] = ["light", "dark", "system"];

/** A miniature window in the theme's colours: sidebar, a surface with an accent bar and text. */
function ThemePreview({ theme, shown }: { theme: ThemeMeta; shown: boolean }) {
  const [bg, surface, accent, text] = theme.swatches;
  return (
    <span
      className={`theme-preview ${shown ? "shown" : ""}`}
      style={{
        ["--p-bg" as string]: bg,
        ["--p-surface" as string]: surface,
        ["--p-accent" as string]: accent,
        ["--p-text" as string]: text,
      }}
    >
      <span className="theme-preview-side" />
      <span className="theme-preview-main" />
    </span>
  );
}

export function ThemePicker({
  corners,
  onChangeCorners,
  theme,
  appliedTheme,
  followSystem,
  onChangeTheme,
  onChangeFollowSystem,
}: {
  corners: CornerStyle;
  onChangeCorners: (style: CornerStyle) => void;
  theme: ThemeId;
  appliedTheme: ThemeId;
  followSystem: boolean;
  onChangeTheme: (theme: ThemeId) => void;
  onChangeFollowSystem: (follow: boolean) => void;
}) {
  const t = useT().settings;
  const chosen = familyOf(theme);
  const applied = THEMES.find((th) => th.id === appliedTheme)!;
  const mode: ModeChoice = followSystem ? "system" : applied.mode;

  const chooseMode = (choice: ModeChoice) => {
    if (choice === "system") {
      onChangeFollowSystem(true);
      return;
    }
    onChangeFollowSystem(false);
    onChangeTheme(chosen[choice].id);
  };
  // Keeps the mode: the family's member for the mode showing now.
  const chooseFamily = (family: ThemeFamily) => onChangeTheme(family[applied.mode].id);

  return (
    <div className="settings-card">
      <div className="settings-card-head theme-picker-head">
        <h3>{t.colorTheme}</h3>
        <div className="pill-group" role="radiogroup" aria-label={t.themeMode}>
          {MODE_CHOICES.map((choice) => (
            <button
              key={choice}
              type="button"
              role="radio"
              aria-checked={mode === choice}
              className={`pill ${mode === choice ? "active" : ""}`}
              title={choice === "system" ? t.followSystemHint : undefined}
              onClick={() => chooseMode(choice)}
            >
              {t.themeModes[choice]}
            </button>
          ))}
        </div>
      </div>
      <div className="settings-row">
        <div className="settings-row-title">{t.corners}</div>
        <div className="pill-group" role="group" aria-label={t.corners}>
          {CORNER_OPTIONS.map((style) => (
            <button
              key={style}
              type="button"
              className={`pill ${corners === style ? "active" : ""}`}
              aria-pressed={corners === style}
              onClick={() => onChangeCorners(style)}
            >
              {t.cornerStyles[style]}
            </button>
          ))}
        </div>
      </div>
      <div className="theme-family-list">
        {THEME_FAMILIES.map((family) => {
          const active = family === chosen;
          const member = family[applied.mode];
          return (
            <button
              key={family.name}
              type="button"
              className={`theme-family ${active ? "active" : ""}`}
              aria-pressed={active}
              title={`${family.light.name} · ${family.dark.name}`}
              onClick={() => chooseFamily(family)}
            >
              <span className="theme-family-previews">
                <ThemePreview theme={family.light} shown={active && applied === family.light} />
                <ThemePreview theme={family.dark} shown={active && applied === family.dark} />
              </span>
              <span className="theme-family-text">
                <span className="theme-family-name">{family.name}</span>
                <span className="theme-family-sub">{t.themeSubtitles[member.id]}</span>
              </span>
            </button>
          );
        })}
      </div>
      {followSystem && (
        <div className="theme-follow-note">{t.followingSystem(applied.name)}</div>
      )}
    </div>
  );
}
