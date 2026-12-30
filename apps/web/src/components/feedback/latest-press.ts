/** What a press came to: a mutation, or several read as one. */
export interface Press {
  error: Error | null;
  /** When it was pressed; 0 if it never was. */
  submittedAt: number;
  reset: () => void;
}

/**
 * Several actions of one place, read as the one pressed last: only its refusal is said, and pressing
 * any of them drops the others'. List a mutation that another one calls before that one.
 */
export function latestPress(...presses: readonly Press[]): Press {
  let last: Press | undefined;
  for (const press of presses) {
    if (!last || press.submittedAt >= last.submittedAt) last = press;
  }
  return {
    error: last?.error ?? null,
    submittedAt: last?.submittedAt ?? 0,
    reset: () => {
      for (const press of presses) press.reset();
    },
  };
}
