// Load a workbench and its report together. A background refresh can start after the user
// navigated away, and two requests for the same selection can finish in either order.
import { useLayoutEffect, useState } from "react";

export function viewLoader<T>(publish: (key: string, data: T) => void) {
  let selected: string | null = null;
  let request = 0;

  function select(key: string | null) {
    selected = key;
    request++;
  }

  async function load(key: string, fetch: (current: () => boolean) => Promise<T | null>) {
    if (key !== selected) return;
    const id = ++request;
    const current = () => request === id;
    try {
      const data = await fetch(current);
      if (current() && data !== null) publish(key, data);
    } catch (error) {
      if (current()) throw error;
    }
  }

  return { select, load };
}

export function useViewData<T>(key: string | null) {
  const [result, setResult] = useState<{ key: string; data: T } | null>(null);
  const [loader] = useState(() => viewLoader<T>((key, data) => setResult({ key, data })));
  useLayoutEffect(() => {
    loader.select(key);
    return () => loader.select(null);
  }, [key, loader]);

  // A render with a new selection precedes the effect that starts its first request.
  return { data: result?.key === key ? result.data : null, load: loader.load };
}
