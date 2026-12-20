// Exercise request ordering with controlled promises and no UI or backend.
import { describe, expect, it, vi } from "vitest";
import { viewLoader } from "./useViewData";

describe("workbench and report requests", () => {
  it("ignores late results and background refreshes for the previous selection", async () => {
    const publish = vi.fn();
    const view = viewLoader<string>(publish);
    view.select("A");
    let finish!: (value: string) => void;
    const old = view.load("A", () => new Promise((resolve) => { finish = resolve; }));
    view.select("B");
    const next = view.load("B", async () => "new");
    const background = vi.fn();
    await view.load("A", background);
    await next;
    finish("old");
    await old;
    expect(background).not.toHaveBeenCalled();
    expect(publish.mock.calls).toEqual([["B", "new"]]);
  });

  it("keeps only the latest refresh, even after returning to the same selection", async () => {
    const publish = vi.fn();
    const view = viewLoader<string>(publish);
    view.select("A");
    const observed = vi.fn();
    const old = view.load("A", async (current) => {
      await Promise.resolve();
      observed(current());
      return "old";
    });
    view.select("B");
    view.select("A");
    const first = view.load("A", async () => "first");
    const second = view.load("A", async () => "second");
    await Promise.all([old, first, second]);
    expect(observed).toHaveBeenCalledWith(false);
    expect(publish.mock.calls).toEqual([["A", "second"]]);
  });

  it("only reports errors for the current request", async () => {
    const view = viewLoader<string>(vi.fn());
    view.select("A");
    const fail = async () => { throw new Error("load failed"); };
    const old = view.load("A", fail);
    view.select("B");
    await old;
    await expect(view.load("B", fail)).rejects.toThrow("load failed");
  });
});
