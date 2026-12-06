// The colour themes and spacing densities the appearance menu offers, and how the themes group
// into families (a light and/or a dark member) for the settings page.

import type { DensityId, ThemeId } from "./types";

export interface ThemeMeta {
  id: ThemeId;
  name: string;
  /** Family name shown in settings; members of a family differ only in light or dark. */
  family: string;
  mode: "light" | "dark";
  /** Background, surface, accent, text. */
  swatches: [string, string, string, string];
  /** Has a camouflage tile (`--camo-<id>-swatch` in tokens.css) for its swatch. */
  camo?: boolean;
}

export const THEMES: ThemeMeta[] = [
  {
    id: "github-light",
    name: "GitHub Light",
    family: "GitHub",
    mode: "light",
    swatches: ["#f6f8fa", "#ffffff", "#0969da", "#1f2328"],
  },
  {
    id: "solarized-light",
    name: "Solarized Light",
    family: "Solarized",
    mode: "light",
    swatches: ["#eee8d5", "#fdf6e3", "#268bd2", "#586e75"],
  },
  {
    id: "catppuccin-latte",
    name: "Catppuccin Latte",
    family: "Catppuccin",
    mode: "light",
    swatches: ["#eff1f5", "#fafbfc", "#1e66f5", "#4c4f69"],
  },
  {
    id: "desert-sand",
    name: "Desert Sand",
    family: "Desert Camo",
    mode: "light",
    swatches: ["#e3d8c1", "#f3ede0", "#4b5634", "#2b2820"],
    camo: true,
  },
  {
    id: "woodland-khaki",
    name: "Woodland Khaki",
    family: "Woodland Camo",
    mode: "light",
    swatches: ["#dbd6c0", "#f1efe4", "#4a5a2c", "#22241b"],
    camo: true,
  },
  {
    id: "one-dark",
    name: "One Dark Pro",
    family: "One Dark Pro",
    mode: "dark",
    swatches: ["#21252b", "#282c34", "#61afef", "#abb2bf"],
  },
  {
    id: "tokyo-night",
    name: "Tokyo Night",
    family: "Tokyo Night",
    mode: "dark",
    swatches: ["#16161e", "#1a1b26", "#7aa2f7", "#a9b1d6"],
  },
  {
    id: "catppuccin-mocha",
    name: "Catppuccin Mocha",
    family: "Catppuccin",
    mode: "dark",
    swatches: ["#181825", "#1e1e2e", "#89b4fa", "#cdd6f4"],
  },
  {
    id: "desert-coyote",
    name: "Desert Coyote",
    family: "Desert Camo",
    mode: "dark",
    swatches: ["#191510", "#1f1b15", "#c9ab78", "#e2d6bc"],
    camo: true,
  },
  {
    id: "woodland-night",
    name: "Woodland Night",
    family: "Woodland Camo",
    mode: "dark",
    swatches: ["#15180f", "#1b1f15", "#a7b37c", "#d5d1ba"],
    camo: true,
  },
];

export interface ThemeFamily {
  name: string;
  light: ThemeMeta | null;
  dark: ThemeMeta | null;
}

/** Themes grouped by family: light-only families first, then dark-only, then families with
 *  both, each group in the order the families first appear in `themes`. */
export function themeFamilies(themes: ThemeMeta[]): ThemeFamily[] {
  const byName = new Map<string, ThemeFamily>();
  for (const theme of themes) {
    let family = byName.get(theme.family);
    if (!family) {
      family = { name: theme.family, light: null, dark: null };
      byName.set(theme.family, family);
    }
    family[theme.mode] = theme;
  }
  const rank = (f: ThemeFamily) => (f.light && f.dark ? 2 : f.light ? 0 : 1);
  // Array.prototype.sort is stable, so first-appearance order holds within each group.
  return [...byName.values()].sort((a, b) => rank(a) - rank(b));
}

/** Spacing densities, in menu order; their names are in the locale files. */
export const DENSITY_OPTIONS: DensityId[] = ["compact", "default", "comfortable"];
