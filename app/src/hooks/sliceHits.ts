// Both session lists lay out rows in one vertical column. Read live bounds so
// scrolling, wrapping and newly inserted rows require no cache invalidation.
type Bounds = Pick<DOMRect, "left" | "right" | "top" | "bottom">;

export function sliceHits<T extends { getBoundingClientRect(): Bounds }>(
  rows: ArrayLike<T>,
  box: Bounds,
  visit: (row: T) => void,
) {
  let lo = 0;
  let hi = rows.length;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (rows[mid].getBoundingClientRect().bottom <= box.top) lo = mid + 1;
    else hi = mid;
  }
  for (let i = lo; i < rows.length; i++) {
    const row = rows[i];
    const r = row.getBoundingClientRect();
    if (r.top >= box.bottom) break;
    if (r.right > box.left && r.left < box.right) visit(row);
  }
}
