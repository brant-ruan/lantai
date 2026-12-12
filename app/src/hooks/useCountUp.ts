// A number that counts up to its value once, when `run` first becomes true; with reduced
// motion (or before it runs) it is the value itself.

import { useEffect, useRef, useState } from "react";

const DURATION_MS = 900;

export function prefersReducedMotion(): boolean {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

export function useCountUp(value: number, run: boolean): number {
  const [shown, setShown] = useState(value);
  const doneRef = useRef(false);

  useEffect(() => {
    if (doneRef.current || !run || prefersReducedMotion() || value <= 0) {
      setShown(value);
      return;
    }
    doneRef.current = true;
    const start = performance.now();
    let frame = 0;
    const tick = (now: number) => {
      const p = Math.min(1, (now - start) / DURATION_MS);
      // Ease out: fast at first, settling slowly.
      setShown(Math.round(value * (1 - Math.pow(1 - p, 3))));
      if (p < 1) frame = requestAnimationFrame(tick);
    };
    setShown(0);
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      setShown(value);
    };
  }, [value, run]);

  return shown;
}
