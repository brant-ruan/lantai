// Check source order and copy without rendering the drawer.
import { expect, test } from "vitest";
import type { TurnDetail } from "../../types";
import { turnMarkdown, turnSummary } from "./turnSummary";

test("copy preserves repeated inputs and includes the final reply once", () => {
  const turn: TurnDetail = {
    turnIndex: 7,
    time: "12:00",
    userPrompt: "start",
    entries: [
      { type: "agent", text: "working" },
      { type: "user", text: "again", time: "12:02" },
      { type: "user", text: "again", time: "12:01" },
      { type: "agent", text: "done" },
    ],
  };
  expect(turnSummary(turn.entries)).toEqual({ conclusion: 3, tools: 0, extraMessages: 1 });
  expect(turnMarkdown(turn, { user: "You", followup: "More", noPrompt: "-", result: "Result" }))
    .toBe("**You** start\n\n**More** 12:02\n\nagain\n\n**More** 12:01\n\nagain\n\n**Result**\n\ndone\n");
});
