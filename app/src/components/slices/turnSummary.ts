// The collapsed card and clipboard keep each user input and the last agent reply in source order.
import type { TurnDetail, TurnEntry } from "../../types";

export function turnSummary(entries: TurnEntry[]) {
  let tools = 0;
  let messages = 0;
  let conclusion = -1;
  entries.forEach((item, index) => {
    if (item.type === "tool") tools++;
    if (item.type === "agent") {
      conclusion = index;
      messages++;
    }
  });
  return { conclusion, tools, extraMessages: Math.max(0, messages - 1) };
}

export function turnMarkdown(
  turn: TurnDetail,
  labels: { user: string; result: string; noPrompt: string; followup: string },
): string {
  const parts = [`**${labels.user}** ${turn.userPrompt || labels.noPrompt}`];
  const { conclusion } = turnSummary(turn.entries);
  turn.entries.forEach((item, index) => {
    if (item.type === "user") {
      parts.push(`**${labels.followup}** ${item.time}\n\n${item.text}`);
    } else if (item.type === "agent" && index === conclusion) {
      parts.push(`**${labels.result}**\n\n${item.text}`);
    }
  });
  return parts.join("\n\n") + "\n";
}
