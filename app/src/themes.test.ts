import { describe, expect, it } from "vitest";
import { THEMES, themeFamilies, type ThemeMeta } from "./themes";

const theme = (id: string, family: string, mode: "light" | "dark"): ThemeMeta => ({
  id: id as ThemeMeta["id"],
  name: id,
  family,
  mode,
  swatches: ["#000000", "#000000", "#000000", "#000000"],
});

describe("themeFamilies", () => {
  it("pairs light and dark members and orders light-only, dark-only, then pairs", () => {
    const families = themeFamilies([
      theme("a-light", "A", "light"),
      theme("b-light", "B", "light"),
      theme("c-dark", "C", "dark"),
      theme("a-dark", "A", "dark"),
      theme("d-dark", "D", "dark"),
    ]);
    expect(families.map((f) => f.name)).toEqual(["B", "C", "D", "A"]);
    expect(families[3].light?.id).toBe("a-light");
    expect(families[3].dark?.id).toBe("a-dark");
    expect(families[0].dark).toBeNull();
    expect(families[1].light).toBeNull();
  });

  it("covers every built-in theme exactly once", () => {
    const ids = themeFamilies(THEMES).flatMap((f) => [f.light?.id, f.dark?.id].filter(Boolean));
    expect(ids.sort()).toEqual(THEMES.map((t) => t.id).sort());
  });
});
