// Resizable layout: a remembered, clamped size and the drag handle that changes it.

import { useCallback, useEffect, useState } from "react";
import { useResizeDrag } from "../hooks/useResizeDrag";
import { useT } from "../i18n";
import { readNumber, storeItem } from "../storage";

/**
 * Persistable numeric layout dimension with clamped range.
 */
export function useResizableValue(
  storageKey: string,
  initial: number,
  min: number,
  max: number,
) {
  const [value, setValue] = useState(() => readNumber(storageKey, initial, min, max));

  useEffect(() => {
    storeItem(storageKey, String(value));
  }, [storageKey, value]);

  const resize = useResizeDrag();
  const startDrag = useCallback(
    (computeNext: (ev: MouseEvent, startValue: number, startX: number) => number) =>
      (downEv: React.MouseEvent) => {
        downEv.preventDefault();
        const startX = downEv.clientX;
        resize((moveEv) => {
          const raw = computeNext(moveEv, value, startX);
          setValue(Math.min(max, Math.max(min, raw)));
        });
      },
    [value, min, max, resize],
  );

  const reset = useCallback(() => {
    setValue(initial);
  }, [initial]);

  return { value, startDrag, reset };
}

export function SplitHandle({
  onMouseDown,
  label,
}: {
  onMouseDown: (e: React.MouseEvent) => void;
  label?: string;
}) {
  const t = useT().resize;
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label ?? t.label}
      title={t.title}
      className="split-handle"
      onMouseDown={onMouseDown}
    />
  );
}
