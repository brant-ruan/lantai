// The time range of the project view, the same control on every project tab. Its options are
// counted in the unit of the roll-up granularity (days, weeks or months).
import { useT } from "../../i18n";
import type { ProjectRangeKey, RollupGranularity } from "../../types";
import { RANGE_OPTIONS, rangeSpan } from "./projectRange";

export function RangeSelect({
  granularity,
  value,
  onChange,
}: {
  granularity: RollupGranularity;
  value: ProjectRangeKey;
  onChange: (range: ProjectRangeKey) => void;
}) {
  const t = useT().rollup;
  const label = (range: ProjectRangeKey) => {
    const span = rangeSpan(range);
    if (!span) return t.allTime;
    if (span.unit === "w") return t.lastWeeks(span.count);
    if (span.unit === "m") return t.lastMonths(span.count);
    if (span.unit === "q") return t.lastQuarters(span.count);
    return t.lastDays(span.count);
  };
  return (
    <div className="ctl-group">
      <select
        className="ctl-select"
        value={value}
        onChange={(e) => onChange(e.target.value as ProjectRangeKey)}
        aria-label={t.timeRange}
      >
        {RANGE_OPTIONS[granularity].map((range) => (
          <option key={range} value={range}>
            {label(range)}
          </option>
        ))}
      </select>
    </div>
  );
}
