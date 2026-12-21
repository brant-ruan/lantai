// Merge nearby completions without delaying generation or losing the last refresh.
export function reportRefresh(refresh: (keys: string[]) => Promise<void>, onError: (error: unknown) => void) {
  const pending = new Set<string>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let running = Promise.resolve();

  function flush() {
    clearTimeout(timer);
    timer = undefined;
    running = running.then(async () => {
      if (!pending.size) return;
      const keys = [...pending];
      pending.clear();
      await refresh(keys);
    }).catch(onError);
    return running;
  }

  return {
    add(key: string) {
      pending.add(key);
      timer ??= setTimeout(() => void flush(), 150);
    },
    flush,
  };
}
