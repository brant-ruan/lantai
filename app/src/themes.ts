// The colour themes and spacing densities the appearance settings offer, how themes pair into
// families (one light and one dark member each), and which theme applies when the app follows
// the system's light or dark appearance.

import type { DensityId, ThemeId } from "./types";

export type ThemeMode = "light" | "dark";

export interface ThemeMeta {
  id: ThemeId;
  name: string;
  /** Family name shown in settings; the two members of a family differ only in light or dark. */
  family: string;
  mode: ThemeMode;
  /** Background, surface, accent, text. */
  swatches: [string, string, string, string];
}

/** In settings order, a family's light member before its dark one. */
export const THEMES: ThemeMeta[] = [
  {
    id: "github-light",
    name: "GitHub Light",
    family: "GitHub",
    mode: "light",
    swatches: ["#f6f8fa", "#ffffff", "#0969da", "#1f2328"],
  },
  {
    id: "github-dark",
    name: "GitHub Dark",
    family: "GitHub",
    mode: "dark",
    swatches: ["#010409", "#0d1117", "#2f81f7", "#e6edf3"],
  },
  {
    id: "lantai-paper",
    name: "Lantai Paper",
    family: "Lantai",
    mode: "light",
    swatches: ["#ece4d3", "#f8f3e8", "#2f5670", "#2b2622"],
  },
  {
    id: "lantai-ink",
    name: "Lantai Ink",
    family: "Lantai",
    mode: "dark",
    swatches: ["#161412", "#1c1a17", "#8fb2c6", "#e3dac8"],
  },
  {
    id: "one-light",
    name: "One Light",
    family: "One",
    mode: "light",
    swatches: ["#eaeaeb", "#fafafa", "#3a6fe0", "#383a42"],
  },
  {
    id: "one-dark",
    name: "One Dark Pro",
    family: "One",
    mode: "dark",
    swatches: ["#21252b", "#282c34", "#61afef", "#abb2bf"],
  },
  {
    id: "tokyo-day",
    name: "Tokyo Night Day",
    family: "Tokyo Night",
    mode: "light",
    swatches: ["#d6d9e4", "#e9eaef", "#2368cc", "#2e3a6e"],
  },
  {
    id: "tokyo-night",
    name: "Tokyo Night",
    family: "Tokyo Night",
    mode: "dark",
    swatches: ["#16161e", "#1a1b26", "#7aa2f7", "#a9b1d6"],
  },
  {
    id: "catppuccin-latte",
    name: "Catppuccin Latte",
    family: "Catppuccin",
    mode: "light",
    swatches: ["#eff1f5", "#fafbfc", "#1e66f5", "#4c4f69"],
  },
  {
    id: "catppuccin-mocha",
    name: "Catppuccin Mocha",
    family: "Catppuccin",
    mode: "dark",
    swatches: ["#181825", "#1e1e2e", "#89b4fa", "#cdd6f4"],
  },
  {
    id: "solarized-light",
    name: "Solarized Light",
    family: "Solarized",
    mode: "light",
    swatches: ["#eee8d5", "#fdf6e3", "#268bd2", "#586e75"],
  },
  {
    id: "solarized-dark",
    name: "Solarized Dark",
    family: "Solarized",
    mode: "dark",
    swatches: ["#00212b", "#002b36", "#268bd2", "#a7b6b6"],
  },
  {
    id: "gruvbox-light",
    name: "Gruvbox Light",
    family: "Gruvbox",
    mode: "light",
    swatches: ["#f2e5bc", "#fbf1c7", "#076678", "#3c3836"],
  },
  {
    id: "gruvbox-dark",
    name: "Gruvbox Dark",
    family: "Gruvbox",
    mode: "dark",
    swatches: ["#1d2021", "#282828", "#83a598", "#ebdbb2"],
  },
  {
    id: "rose-pine-dawn",
    name: "Rosé Pine Dawn",
    family: "Rosé Pine",
    mode: "light",
    swatches: ["#f2e9e1", "#fffaf3", "#286983", "#575279"],
  },
  {
    id: "rose-pine-moon",
    name: "Rosé Pine Moon",
    family: "Rosé Pine",
    mode: "dark",
    swatches: ["#232136", "#2a273f", "#c4a7e7", "#e0def4"],
  },
  {
    id: "desert-sand",
    name: "Desert Sand",
    family: "Desert Camo",
    mode: "light",
    swatches: ["#e3d8c1", "#f3ede0", "#4b5634", "#2b2820"],
  },
  {
    id: "desert-coyote",
    name: "Desert Coyote",
    family: "Desert Camo",
    mode: "dark",
    swatches: ["#191510", "#1f1b15", "#c9ab78", "#e2d6bc"],
  },
  {
    id: "woodland-khaki",
    name: "Woodland Khaki",
    family: "Woodland Camo",
    mode: "light",
    swatches: ["#dbd6c0", "#f1efe4", "#4a5a2c", "#22241b"],
  },
  {
    id: "woodland-night",
    name: "Woodland Night",
    family: "Woodland Camo",
    mode: "dark",
    swatches: ["#15180f", "#1b1f15", "#a7b37c", "#d5d1ba"],
  },
  {
    id: "classic-98-light",
    name: "Classic 98 Light",
    family: "Classic 98",
    mode: "light",
    swatches: ["#d4d0c8", "#ffffff", "#000080", "#000000"],
  },
  {
    id: "classic-98-dark",
    name: "Classic 98 Dark",
    family: "Classic 98",
    mode: "dark",
    swatches: ["#383940", "#191a20", "#a6c6ff", "#f5f5f2"],
  },
];

export const DEFAULT_THEME: ThemeId = "github-light";

export interface ThemeFamily {
  name: string;
  light: ThemeMeta;
  dark: ThemeMeta;
}

/** Themes grouped by family, in the order families first appear. Every family must have exactly
 *  one light and one dark member, so following the system appearance always has a theme to pick. */
export function themeFamilies(themes: ThemeMeta[]): ThemeFamily[] {
  const byName = new Map<string, Partial<Record<ThemeMode, ThemeMeta>>>();
  for (const theme of themes) {
    const members = byName.get(theme.family) ?? {};
    if (members[theme.mode]) {
      throw new Error(`theme family ${theme.family} has two ${theme.mode} themes`);
    }
    members[theme.mode] = theme;
    byName.set(theme.family, members);
  }
  return [...byName.entries()].map(([name, { light, dark }]) => {
    if (!light || !dark) throw new Error(`theme family ${name} lacks a light or dark theme`);
    return { name, light, dark };
  });
}

export const THEME_FAMILIES = themeFamilies(THEMES);

/** The family a theme belongs to. */
export function familyOf(id: ThemeId, families: ThemeFamily[] = THEME_FAMILIES): ThemeFamily {
  const family = families.find((f) => f.light.id === id || f.dark.id === id);
  if (!family) throw new Error(`unknown theme ${id}`);
  return family;
}

/** The theme to apply: the chosen one, or, when following the system, the member of its family
 *  that matches the system's appearance. */
export function appliedTheme(
  chosen: ThemeId,
  followSystem: boolean,
  systemDark: boolean,
  families: ThemeFamily[] = THEME_FAMILIES,
): ThemeId {
  if (!followSystem) return chosen;
  const family = familyOf(chosen, families);
  return (systemDark ? family.dark : family.light).id;
}

/** An explicit corner choice overrides the theme, including when the system switches modes. */
export const CORNER_OPTIONS = ["theme", "square", "rounded"] as const;
export type CornerStyle = (typeof CORNER_OPTIONS)[number];

/** Spacing densities, in menu order; their names are in the locale files. */
export const DENSITY_OPTIONS: DensityId[] = ["compact", "default", "comfortable"];
