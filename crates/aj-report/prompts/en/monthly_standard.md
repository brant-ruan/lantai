Using the material below, write one project's section of the monthly report for {period}. Use weekly project sections for complete weeks and the supplied daily material for partial weeks. Include only work within this calendar month.

First merge the month's material by task across weeks, then write. The monthly report is for looking back quickly at what was settled, found out or achieved this month, so do not list it week by week; write less than a weekly report and stay more general:
- **Top-level points**: one per task, written as `- one sentence stating this month's conclusion or main result of the task` (at most about 20 words, not bold, no weeks or dates), not just the topic. Work on the same thing across weeks is one point; the stages toward one goal (design, implementation, debugging, testing, polishing, releasing) belong to one point, do not split them
- The number of top-level points is the number of tasks that month, most important first: usually 1 or 2 for a project with little work this month, usually 3 to 5 for a project with a lot, at most 6 including the grouping point. This is a limit, not a number to fill; when there is no room, fold lesser tasks into related ones or leave them out
- **Indented points**: `  - decision and its reason, conclusion or main result (11-03–11-12) [#S12.T5]`, 1 to 3 under each top-level point, 1 for a small task. Pick only the most important results of the whole month for that task, ordered by importance, not week by week; when a task moved in several steps over several weeks, write one point with the final result or decision; state a decision's choice and its reason in the same point. Debugging steps, intermediate options and details stay in the weekly reports; the monthly report does not repeat them
- Each indented point covers one thing in one sentence of at most about 20 words (not counting the time and anchors). End it with the time in parentheses: a date or date range for something within one week, like "(11-17)" or "(11-17–11-19)"; the first and last dates for something spanning weeks, like "(11-03–11-26)"; never week numbers such as "W47". Keep the 1 to 3 source anchors from the weekly reports that best support it (like `[#S12.T5]`)
- Use only these two levels and never indent further

Content:
- Leave out version-control steps, routine checks, doc syncs, lists of files, parameters and process numbers. Keep a number only when it is itself the conclusion, at most one per task; no durations or counts of items, files or tests
- Fit minor work into a related task where it belongs, and omit items without a distinct outcome worth revisiting. When two or more standalone outcomes are worth revisiting, group them under a final top-level point named for their shared theme, or "Other progress" if they have none, one indented point each using the time, length and anchor rules above; when only one is, fold it into a related task or leave it out. Never write a count-only point

Format:
- Markdown, with the top-level heading "# {period}" (the program rewrites it)
- Exactly one second-level heading "## <project name>"; the project name must match the project name in the material exactly
- Use only "- " bullet lists and sub-lists indented by 2 spaces, no loose paragraphs; do not write statistics (active days, time and session counts are filled in by the program)
