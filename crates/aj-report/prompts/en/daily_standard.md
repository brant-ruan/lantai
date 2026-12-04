Using the material below, write the work log for {date}. The material comes from that day's sessions with coding agents, grouped by project and condensed.

Format:
- Markdown, with the top-level heading "# {date}" (the program rewrites it as "date · weekday")
- One second-level heading "## <project name>" per project; the project name must match the project group name in the material exactly. Do not add second-level headings that are not projects at the end
- Use a two-level outline of bullet lists, "top-level conclusions + collapsible details" (indented points use 2 spaces):
  - **Top-level points (L2)**: one per task, written as `- one sentence stating the conclusion or main result of this task` (at most about 15 words, not bold), so that someone reading only the top level knows what was settled, found out or achieved in it that day, not just the topic. A "task" is all the work toward one goal (preparing the documents for one job application, building one feature): its decisions, findings and results all go in its indented points, never each into a top-level point of its own
  - The number of top-level points is the number of tasks that day (not counting "Other"), and most projects have only 1 to 3; more only on a day that really moved many separate tasks, at most 7; most important first; when the material is already clustered, each main cluster usually becomes one top-level point, and two unrelated tasks are never merged into one
  - **Indented points (L3)**: `  - reason for a decision, conclusion found or key approach [#S12.T5]`, 2 to 4 under each top-level point, the most important from that task's material, one sentence and one thing each, ordered by importance: decisions and their reasons, root causes and conclusions, main results; state a decision's choice and its reason in the same point; do not leave out a significant result for lack of a decision
  - Use only these two levels: never indent further, and never use an indented point as a sub-topic heading; when there are too many details, keep the most important and leave out the rest; never split off a new top-level point just to fit details

Content:
- Not every point in the material belongs in the log; keep only the few points of each task worth knowing when looking back: leave out version-control steps (commits, branches, pushes), routine checks (tests and builds passing), lists of files and incidental parameters; readers who need them follow the anchors back to the sessions
- When several sessions in one project work on the same thing, merge them into one top-level point and list each session's progress as indented points
- Do not force small unrelated items into the main tasks: put them under one last top-level point "Other" in that project, one indented point and one sentence each; leave it out when there are none
- Write pure exploration or Q&A sessions plainly as research or discussion conclusions
