// Which projects an assignment menu offers.

/** Archived projects are offered only when already chosen, so the menu can show it. */
export function assignableProjects<T extends { id: number; archived?: boolean }>(
  projects: T[],
  current?: number | null,
): T[] {
  return projects.filter((p) => !p.archived || p.id === current);
}

/** Share one label index across closed pickers. Only an open menu needs choices. */
export function assignmentOptions<T extends { id: number; name: string; archived?: boolean }>(
  projects: T[],
) {
  const byValue = new Map(projects.map((p) => [String(p.id), p]));
  return {
    current: (value: string) => byValue.get(value),
    choices: (id?: number) => assignableProjects(projects, id),
  };
}
