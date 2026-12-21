// Memoized rows keep one event handler that always sees the last committed view.
import { useCallback, useLayoutEffect, useRef } from "react";

export function useStableEvent<A extends unknown[], R>(handler: (...args: A) => R) {
  const current = useRef(handler);
  useLayoutEffect(() => {
    current.current = handler;
  }, [handler]);
  return useCallback((...args: A) => current.current(...args), []);
}
