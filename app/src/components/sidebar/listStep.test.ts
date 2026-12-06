import { describe, expect, it } from "vitest";
import { arrowStep, stepKey } from "./listStep";

const key = (k: string, mods: Partial<Record<"metaKey" | "ctrlKey" | "altKey" | "shiftKey", boolean>> = {}) => ({
  key: k,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...mods,
});

describe("arrowStep", () => {
  it("maps plain Up and Down to a step", () => {
    expect(arrowStep(key("ArrowDown"))).toBe(1);
    expect(arrowStep(key("ArrowUp"))).toBe(-1);
  });

  it("ignores other keys and modified arrows", () => {
    expect(arrowStep(key("ArrowLeft"))).toBeNull();
    expect(arrowStep(key("j"))).toBeNull();
    expect(arrowStep(key("ArrowDown", { metaKey: true }))).toBeNull();
    expect(arrowStep(key("ArrowDown", { ctrlKey: true }))).toBeNull();
    expect(arrowStep(key("ArrowUp", { altKey: true }))).toBeNull();
    expect(arrowStep(key("ArrowUp", { shiftKey: true }))).toBeNull();
  });
});

describe("stepKey", () => {
  const days = ["2026-12-06", "2026-12-04", "2026-12-01"];

  it("moves to the row below or above", () => {
    expect(stepKey(days, "2026-12-04", 1)).toBe("2026-12-01");
    expect(stepKey(days, "2026-12-04", -1)).toBe("2026-12-06");
  });

  it("stops at the ends", () => {
    expect(stepKey(days, "2026-12-06", -1)).toBeNull();
    expect(stepKey(days, "2026-12-01", 1)).toBeNull();
    expect(stepKey([], "2026-12-01", 1)).toBeNull();
  });

  it("starts at the top when nothing is selected", () => {
    expect(stepKey(days, "", 1)).toBe("2026-12-06");
    expect(stepKey(days, "", -1)).toBe("2026-12-06");
  });

  it("steps from where a period missing from the list would sit", () => {
    expect(stepKey(days, "2026-12-05", 1)).toBe("2026-12-04");
    expect(stepKey(days, "2026-12-05", -1)).toBe("2026-12-06");
    expect(stepKey(days, "2026-12-07", -1)).toBeNull();
    expect(stepKey(days, "2026-12-07", 1)).toBe("2026-12-06");
    expect(stepKey(days, "2026-11-30", 1)).toBeNull();
    expect(stepKey(days, "2026-11-30", -1)).toBe("2026-12-01");
  });

  it("works for ascending lists and other period keys", () => {
    const weeks = ["2026-W47", "2026-W49", "2026-W50"];
    expect(stepKey(weeks, "2026-W49", 1)).toBe("2026-W50");
    expect(stepKey(weeks, "2026-W48", 1)).toBe("2026-W49");
    expect(stepKey(weeks, "2026-W48", -1)).toBe("2026-W47");
    expect(stepKey(["2026-12"], "2026-12", 1)).toBeNull();
    expect(stepKey(["2026-12"], "2026-11", -1)).toBe("2026-12");
  });
});
