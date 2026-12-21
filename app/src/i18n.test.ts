// Check cached sidebar labels against the local calendar across language changes.
import { expect, it } from "vitest";
import { weekdayName } from "./i18n";

it("keeps short weekdays aligned across leap days, year boundaries and language changes", () => {
  for (const lang of ["en", "zh-Hans", "en"]) {
    const format = new Intl.DateTimeFormat(lang, { weekday: "short" });
    for (const start of ["2024-02-27", "2024-03-08", "2025-12-27"]) {
      const date = new Date(start + "T00:00:00");
      for (let i = 0; i < 8; i++) {
        const ymd = [date.getFullYear(), date.getMonth() + 1, date.getDate()]
          .map((n) => String(n).padStart(2, "0")).join("-");
        expect(weekdayName(lang, ymd)).toBe(format.format(date));
        date.setDate(date.getDate() + 1);
      }
    }
  }
});
