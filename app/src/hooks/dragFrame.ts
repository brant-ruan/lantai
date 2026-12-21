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
