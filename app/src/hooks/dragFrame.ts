// Keep only the latest pointer position between frames, including a short drag
// that ends before the browser runs its first animation callback.
import { flushSync } from "react-dom";

export function dragFrame(update: () => void) {
  let frame: number | null = null;
  function cancel() {
    if (frame !== null) cancelAnimationFrame(frame);
    frame = null;
  }
  return {
    schedule() {
      if (frame !== null) return;
      frame = requestAnimationFrame(() => {
        frame = null;
        // React would otherwise defer the DOM change to the following frame.
        flushSync(update);
      });
    },
    flush() {
      if (frame === null) return;
      cancel();
      update();
    },
    cancel,
  };
}

// Release and blur commit the final move. The returned cleanup discards it
// when the view goes away. Always detach listeners, even if an update fails.
export function trackDrag(
  pending: ReturnType<typeof dragFrame>,
  move: (event: MouseEvent) => void,
  cleanup: () => void,
  finish?: (event: Event) => void,
) {
  function cancel() {
    pending.cancel();
    window.removeEventListener("mousemove", move);
    window.removeEventListener("mouseup", end);
    window.removeEventListener("blur", end);
    cleanup();
  }
  function end(event: Event) {
    try {
      pending.flush();
    } finally {
      cancel();
    }
    finish?.(event);
  }
  window.addEventListener("mousemove", move);
  window.addEventListener("mouseup", end);
  window.addEventListener("blur", end);
  return cancel;
}
