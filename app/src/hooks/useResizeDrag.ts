// Shared horizontal drag for panel splitters and report edges.
import { useCallback, useEffect, useRef } from "react";
import { dragFrame } from "./dragFrame";

export function useResizeDrag() {
  const stop = useRef<(() => void) | null>(null);
  useEffect(() => () => stop.current?.(), []);

  return useCallback((resize: (event: MouseEvent) => void, finish?: () => void) => {
    stop.current?.();
    document.body.style.userSelect = "none";
    document.body.style.cursor = "col-resize";
    let latest: MouseEvent;
    const pending = dragFrame(() => resize(latest));
    function move(event: MouseEvent) {
      latest = event;
      pending.schedule();
    }
    function cancel() {
      pending.cancel();
      stop.current = null;
      document.body.style.userSelect = "";
      document.body.style.cursor = "";
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", end);
      window.removeEventListener("blur", end);
    }
    function end() {
      pending.flush();
      cancel();
      finish?.();
    }
    stop.current = cancel;
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", end);
    window.addEventListener("blur", end);
  }, []);
}
