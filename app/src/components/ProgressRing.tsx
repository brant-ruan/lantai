// A small ring that fills as a job's steps finish: `done` of `total`.

export function ProgressRing({ done, total }: { done: number; total: number }) {
  const r = 6;
  const length = 2 * Math.PI * r;
  const share = total > 0 ? Math.min(done / total, 1) : 0;
  return (
    <svg
      className="progress-ring"
      width="16"
      height="16"
      viewBox="0 0 16 16"
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={total}
      aria-valuenow={done}
    >
      <circle className="progress-ring-track" cx="8" cy="8" r={r} />
      <circle
        className="progress-ring-fill"
        cx="8"
        cy="8"
        r={r}
        strokeDasharray={length}
        strokeDashoffset={length * (1 - share)}
      />
    </svg>
  );
}
