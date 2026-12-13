// Bringing one project's section of a report into view after navigating to the report, which
// may still be loading: waits for `.report-section-card[data-section]` (set in `anchors.tsx`)
// to render, then scrolls it to the top and marks it briefly.

const WAIT_MS = 3000;
const MARK_MS = 1600;

/** Scroll the section headed `heading` into view once it renders; gives up after a while. */
export function focusReportSection(heading: string) {
  const startedAt = performance.now();
  const tick = () => {
    const el = Array.from(
      document.querySelectorAll<HTMLElement>(".report-section-card[data-section]"),
    ).find((e) => e.dataset.section === heading);
    if (el) {
      el.scrollIntoView({ block: "start", behavior: "smooth" });
      el.classList.add("is-focused");
      window.setTimeout(() => el.classList.remove("is-focused"), MARK_MS);
      return;
    }
    if (performance.now() - startedAt < WAIT_MS) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}
