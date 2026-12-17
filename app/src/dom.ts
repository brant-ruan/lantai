// Small DOM helpers shared by keyboard handlers.

/** Whether a key event comes from a field the user is typing in. */
export function isTextInput(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return (
    !!el &&
    (el.tagName === "INPUT" ||
      el.tagName === "TEXTAREA" ||
      el.tagName === "SELECT" ||
      el.isContentEditable)
  );
}

/** Keyboard event fields needed to detect an active IME composition. */
export interface ImeKeyEvent {
  isComposing: boolean;
  key: string;
  keyCode: number;
}

/**
 * Whether a keyboard event belongs to an IME composition.
 * WebKit fires `compositionend` before the confirming `keydown` (bug #165004), so
 * `isComposing` is already false there while `keyCode` is still 229 (`VK_PROCESSKEY`).
 */
export function isImeKey(e: ImeKeyEvent | { nativeEvent: ImeKeyEvent }): boolean {
  const ev = "nativeEvent" in e ? e.nativeEvent : e;
  return ev.isComposing || ev.key === "Process" || ev.keyCode === 229;
}

/** Whether a modal dialog is open (it owns Escape then). */
export function modalOpen(): boolean {
  return document.querySelector(".modal-backdrop") !== null;
}
