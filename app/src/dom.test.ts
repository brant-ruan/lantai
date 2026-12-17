import { describe, expect, it } from "vitest";
import { isImeKey } from "./dom";

describe("isImeKey", () => {
  it("recognizes standard composing key events", () => {
    expect(isImeKey({ isComposing: true, key: "Enter", keyCode: 13 })).toBe(true);
    expect(isImeKey({ isComposing: false, key: "Process", keyCode: 0 })).toBe(true);
  });

  it("recognizes WebKit's post-compositionend Enter with keyCode 229", () => {
    expect(isImeKey({ isComposing: false, key: "Enter", keyCode: 229 })).toBe(true);
    expect(
      isImeKey({ nativeEvent: { isComposing: false, key: "Enter", keyCode: 229 } }),
    ).toBe(true);
  });

  it("returns false for ordinary keys", () => {
    expect(isImeKey({ isComposing: false, key: "Enter", keyCode: 13 })).toBe(false);
    expect(isImeKey({ isComposing: false, key: "Escape", keyCode: 27 })).toBe(false);
    expect(
      isImeKey({ nativeEvent: { isComposing: false, key: "Enter", keyCode: 13 } }),
    ).toBe(false);
  });
});
