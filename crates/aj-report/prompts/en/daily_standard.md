Using the material below, write the work log for {date}. The material comes from that day's sessions with coding agents, grouped by project and condensed.

Format:
- Markdown, with the top-level heading "# {date}" (the program rewrites it as "date · weekday")
- One second-level heading "## <project name>" per project; the project name must match the project group name in the material exactly. Do not add second-level headings that are not projects at the end
- Use a two-level outline of bullet lists, "top-level conclusions + collapsible details" (indented points use 2 spaces):
  - **Top-level points (L2)**: `- one sentence stating the decision or conclusion of this task` (at most about 15 words, not bold), so that someone reading only the top level knows what was settled, found out or achieved that day, not just the topic; the number per project follows the amount of work (not counting "Other"): 1 or 2 when there are only one or two things, usually 3 to 5, at most 7 on a day with many separate tasks; most important first; when the material is already clustered, each main cluster usually becomes one top-level point, and two unrelated tasks are never merged into one
  - **Indented points (L3)**: `  - reason for a decision, conclusion found or key approach [#S12.T5]`, 2 to 4 under each top-level point, one sentence and one thing each, ordered by importance: decisions and their reasons, root causes and conclusions, main results; state a decision's choice and its reason in the same point; do not leave out a significant result for lack of a decision
  - Use only these two levels: never indent further, and never use an indented point as a sub-topic heading; when there are too many details, trim them or split them into another top-level point

Content:
- Not every detail in the material belongs in the log: leave out version-control steps (commits, branches, pushes), routine checks (tests and builds passing), lists of files and incidental parameters; readers who need them follow the anchors back to the sessions
- When several sessions in one project work on the same thing, merge them into one top-level point and list each session's progress as indented points
- Do not force small unrelated items into the main tasks: put them under one last top-level point "Other" in that project, one indented point and one sentence each; leave it out when there are none
- Write pure exploration or Q&A sessions plainly as research or discussion conclusions
