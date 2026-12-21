// Theme, corner and density preferences: persisted per viewer and applied to the document root. With
// "follow system" on, the chosen theme's family switches between its light and dark member as the
// system appearance changes.

import { useEffect, useState } from "react";
import { appliedTheme, CORNER_OPTIONS, DEFAULT_THEME, THEMES, type CornerStyle } from "../themes";
import type { DensityId, ThemeId } from "../types";
import { readChoice, storeItem } from "../storage";

const DARK_QUERY = "(prefers-color-scheme: dark)";

/** The theme this viewer chose (the default until they choose one). */
function storedTheme(): ThemeId {
  return readChoice(
    "aj-theme",
    THEMES.map((t) => t.id),
    DEFAULT_THEME,
  );
}

const CORNER_KEY = "aj-corners";

export function storedCorners(): CornerStyle {
  return readChoice(CORNER_KEY, CORNER_OPTIONS, "theme");
}

function storedFollowSystem(): boolean {
  return readChoice("aj-theme-follow-system", ["on", "off"], "off") === "on";
}

function systemIsDark(): boolean {
  return window.matchMedia(DARK_QUERY).matches;
}

/** The theme to show now, from stored preferences (for screens shown before the app loads). */
export function storedAppliedTheme(): ThemeId {
  return appliedTheme(storedTheme(), storedFollowSystem(), systemIsDark());
}

export function useAppearance() {
  const [theme, setTheme] = useState<ThemeId>(storedTheme);
  const [followSystem, setFollowSystem] = useState(storedFollowSystem);
  const [systemDark, setSystemDark] = useState(systemIsDark);
  const [corners, setCorners] = useState(storedCorners);
  const [density, setDensity] = useState<DensityId>(() =>
    readChoice("aj-density", ["compact", "default", "comfortable"], "default"),
  );
  const applied = appliedTheme(theme, followSystem, systemDark);

  useEffect(() => {
    const query = window.matchMedia(DARK_QUERY);
    const update = () => setSystemDark(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = applied;
  }, [applied]);

  useEffect(() => {
    storeItem("aj-theme", theme);
  }, [theme]);

  useEffect(() => {
    storeItem("aj-theme-follow-system", followSystem ? "on" : "off");
  }, [followSystem]);

  useEffect(() => {
    document.documentElement.dataset.corners = corners;
    storeItem(CORNER_KEY, corners);
  }, [corners]);

  useEffect(() => {
    document.documentElement.dataset.density = density;
    storeItem("aj-density", density);
  }, [density]);

  return {
    theme,
    setTheme,
    followSystem,
    setFollowSystem,
    appliedTheme: applied,
    corners,
    setCorners,
    density,
    setDensity,
  };
}
