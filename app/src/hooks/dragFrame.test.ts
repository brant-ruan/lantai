// Pointer bursts, early release and teardown must never replay stale work.
import { afterEach, expect, it, vi } from "vitest";
import { dragFrame, trackDrag } from "./dragFrame";

afterEach(() => vi.unstubAllGlobals());

it("keeps the last movement, flushes once on release and cancels on teardown", () => {
  const callbacks = new Map<number, FrameRequestCallback>();
  let id = 0;
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    callbacks.set(id, callback);
    return id++;
  });
  vi.stubGlobal("cancelAnimationFrame", (key: number) => callbacks.delete(key));
  const seen: number[] = [];
  let x = 0;
  const pending = dragFrame(() => seen.push(x));
  for (x = 0; x < 10; x++) pending.schedule();
  expect(callbacks.size).toBe(1);
  callbacks.get(0)!(0);
  callbacks.clear();
  pending.flush();
  expect(seen).toEqual([10]);
  pending.schedule();
  x = 20;
  pending.flush();
  pending.flush();
  expect(callbacks.size).toBe(0);
  pending.schedule();
  pending.cancel();
  pending.flush();
  expect(callbacks.size).toBe(0);
  expect(seen).toEqual([10, 20]);
});

it.each(["mouseup", "blur", "unmount"])("cleans up once on %s", (reason) => {
  const events = new EventTarget();
  vi.stubGlobal("window", events);
  const calls: string[] = [];
  const pending = {
    schedule: () => calls.push("move"),
    flush: () => calls.push("flush"),
    cancel: () => calls.push("cancel"),
  };
  const stop = trackDrag(
    pending,
    pending.schedule,
    () => calls.push("cleanup"),
    (event) => calls.push(event.type),
  );
  events.dispatchEvent(new Event("mousemove"));
  if (reason === "unmount") stop();
  else events.dispatchEvent(new Event(reason));
  for (const type of ["mousemove", "mouseup", "blur"]) events.dispatchEvent(new Event(type));
  expect(calls).toEqual(reason === "unmount"
    ? ["move", "cancel", "cleanup"]
    : ["move", "flush", "cancel", "cleanup", reason]);
});
