// Timing and failure cases for the report completion queue.
import { afterEach, expect, it, vi } from "vitest";
import { reportRefresh } from "./reportRefresh";

afterEach(() => { vi.useRealTimers(); });

it("coalesces a burst and flushes the final keys before the timer", async () => {
  vi.useFakeTimers();
  const refresh = vi.fn(async (_keys: string[]) => {});
  const queue = reportRefresh(refresh, vi.fn());
  for (let i = 0; i < 20; ++i) queue.add(String(i));
  await vi.advanceTimersByTimeAsync(150);
  expect(refresh).toHaveBeenCalledTimes(1);
  expect(refresh.mock.calls[0][0]).toHaveLength(20);
  queue.add("last");
  queue.add("last");
  await queue.flush();
  await vi.runAllTimersAsync();
  expect(refresh).toHaveBeenCalledTimes(2);
  expect(refresh).toHaveBeenLastCalledWith(["last"]);
});

it("waits for a slow refresh and drains changes even after failure", async () => {
  vi.useFakeTimers();
  let reject!: (err: Error) => void;
  const refresh = vi.fn().mockImplementationOnce(() => new Promise((_, fail) => { reject = fail; }));
  const error = vi.fn();
  const queue = reportRefresh(refresh, error);
  queue.add("one");
  await vi.advanceTimersByTimeAsync(150);
  queue.add("two");
  const finished = queue.flush();
  expect(refresh).toHaveBeenCalledTimes(1);
  reject(new Error("busy"));
  await finished;
  expect(error).toHaveBeenCalledTimes(1);
  expect(refresh).toHaveBeenLastCalledWith(["two"]);
});
