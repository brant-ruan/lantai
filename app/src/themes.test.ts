import { describe, expect, it } from "vitest";
import { THEMES, appliedTheme, familyOf, themeFamilies, type ThemeMeta } from "./themes";
import type { ThemeId } from "./types";

const theme = (id: string, family: string, mode: "light" | "dark"): ThemeMeta => ({
  id: id as ThemeId,
  name: id,
  family,
  mode,
  swatches: ["#000000", "#000000", "#000000", "#000000"],
});

describe("themeFamilies", () => {
  it("pairs light and dark members in first-appearance order", () => {
    const families = themeFamilies([
      theme("b-dark", "B", "dark"),
      theme("a-light", "A", "light"),
      theme("b-light", "B", "light"),
      theme("a-dark", "A", "dark"),
    ]);
    expect(families.map((f) => f.name)).toEqual(["B", "A"]);
    expect(families[1].light.id).toBe("a-light");
    expect(families[1].dark.id).toBe("a-dark");
  });

  it("rejects a family without both modes or with a mode twice", () => {
    expect(() => themeFamilies([theme("a-light", "A", "light")])).toThrow();
    expect(() =>
      themeFamilies([
        theme("a-light", "A", "light"),
        theme("a-light-2", "A", "light"),
        theme("a-dark", "A", "dark"),
      ]),
    ).toThrow();
  });

  it("covers every built-in theme exactly once", () => {
    const ids = themeFamilies(THEMES).flatMap((f) => [f.light.id, f.dark.id]);
    expect(ids.sort()).toEqual(THEMES.map((t) => t.id).sort());
  });
});

describe("appliedTheme", () => {
  it("keeps the chosen theme unless following the system", () => {
    expect(appliedTheme("tokyo-night", false, false)).toBe("tokyo-night");
    expect(appliedTheme("github-light", false, true)).toBe("github-light");
  });

  it("follows the system with the chosen theme's family", () => {
    expect(appliedTheme("tokyo-night", true, false)).toBe("tokyo-day");
    expect(appliedTheme("tokyo-night", true, true)).toBe("tokyo-night");
    expect(appliedTheme("lantai-paper", true, true)).toBe("lantai-ink");
  });

  it("finds a theme's family", () => {
    expect(familyOf("one-light").dark.id).toBe("one-dark");
  });
});
