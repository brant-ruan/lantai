// Compare the live row search with the original exhaustive rectangle test.
import { expect, it } from "vitest";
import { sliceHits } from "./sliceHits";

it("preserves strict edges and order across gaps, reflow and scrolling", () => {
  let scroll = 0;
  let step = 24;
  const rows = Array.from({ length: 60 }, (_, id) => ({
    id,
    getBoundingClientRect() {
      const top = step * id - scroll;
      return { top, bottom: top + 12 + id % 9, left: id % 3, right: 70 };
    },
  }));
  for (scroll of [0, 100.5, 975]) {
    step += 2;
    for (const top of [-20, 0, 12, 26, 31.5, 120, 2000]) {
      for (const bottom of [top, top + 2, top + 90, 2400]) {
        for (const [left, right] of [[-1, 0], [0, 1], [5, 5], [1, 71], [70, 90]]) {
          const hits: number[] = [];
          sliceHits(rows, { left, top, right, bottom }, (row) => hits.push(row.id));
          const expected = rows.filter((row) => {
            const r = row.getBoundingClientRect();
            return r.right > left && r.left < right && r.bottom > top && r.top < bottom;
          });
          expect(hits).toEqual(expected.map((row) => row.id));
        }
      }
    }
  }
  sliceHits([], { left: 0, top: 0, right: 1, bottom: 1 }, () => { throw Error("empty"); });
});

it("skips distant rows without measuring the entire list", () => {
  let reads = 0;
  const rows = Array.from({ length: 10000 }, (_, id) => ({
    id,
    getBoundingClientRect() {
      reads++;
      return { top: id, bottom: id + 1, left: 0, right: 10 };
    },
  }));
  const hits: number[] = [];
  sliceHits(rows, { top: 9800, bottom: 9803, left: 0, right: 10 }, (row) => hits.push(row.id));
  expect(hits).toEqual([9800, 9801, 9802]);
  expect(reads).toBeLessThanOrEqual(18);
});
