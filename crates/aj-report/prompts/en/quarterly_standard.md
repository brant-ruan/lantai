Using the material below, write one project's section of the quarterly report for {period}. The material is this project's sections from each monthly report of the quarter, month by month.

First merge the quarter's material by thread across months, then write. The quarterly report is for looking back at which few threads moved forward over these three months and where each ended up, so do not list it month by month; write less than a monthly report and stay more general:
- **Top-level points**: one per thread, written as `- one sentence stating where this thread ended up this quarter: its conclusion or main result` (at most about 20 words, not bold, no months or dates), not just the topic. Work on the same thing across months is one point; the stages toward one goal (design, implementation, debugging, testing, releasing) belong to one point, do not split them
- The number of top-level points is the number of threads that quarter, most important first: results that changed the project's state (launched, released, migrated, a design settled) come before routine progress. Usually 1 or 2 for a project with little work this quarter, usually 3 or 4 for a project with a lot, at most 5 including the grouping point. This is a limit, not a number to fill; when there is no room, fold lesser threads into related ones or leave them out
- **Indented points**: `  - result or decision and its reason (10-08–11-20) [#S12.T5]`, 1 or 2 under each top-level point, 1 for a small thread. Pick only the most important results or decisions of the whole quarter for that thread, ordered by importance, not month by month; when a thread moved in several steps over several months, write one point with the final result or decision; state a decision's choice and its reason in the same point. Steps along the way and details stay in the monthly reports; the quarterly report does not repeat them
- Each indented point covers one thing in one sentence of at most about 20 words (not counting the time and anchors). End it with the time in parentheses: a date or date range, like "(11-17)" or "(10-08–11-20)"; never month or week numbers such as "October" or "W47". Keep the 1 or 2 source anchors from the monthly reports that best support it (like `[#S12.T5]`)
- Use only these two levels and never indent further

Content:
- Leave out version-control steps, routine checks, doc syncs, lists of files, parameters and process numbers. Keep a number only when it is itself the conclusion, at most one per thread; no durations or counts of items, files or tests
- Fit minor work into a related thread where it belongs, and omit items without a distinct outcome worth revisiting. When two or more standalone outcomes are worth revisiting, group them under a final top-level point named for their shared theme, or "Other progress" if they have none, one indented point each using the time, length and anchor rules above; when only one is, fold it into a related thread or leave it out. Never write a count-only point

Format:
- Markdown, with the top-level heading "# {period}" (the program rewrites it)
- Exactly one second-level heading "## <project name>"; the project name must match the project name in the material exactly
- Use only "- " bullet lists and sub-lists indented by 2 spaces, no loose paragraphs; do not write statistics (active days, time and session counts are filled in by the program)
