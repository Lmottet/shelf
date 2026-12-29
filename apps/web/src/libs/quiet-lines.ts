import { useEffect, useState } from 'react';

// A quiet line is shown once: this browser remembers which it has shown, on any page.

const storageKey = 'shelf.quiet';
/** Old ones are about days long gone. */
const kept = 200;

function shown(): string[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]');
    return Array.isArray(stored) ? stored.filter((id) => typeof id === 'string') : [];
  } catch {
    return [];
  }
}

function markShown(ids: readonly string[]) {
  const before = shown();
  const added = ids.filter((id) => !before.includes(id));
  if (added.length === 0) return;
  try {
    localStorage.setItem(storageKey, JSON.stringify([...before, ...added].slice(-kept)));
  } catch {
    // Storage refused: the line shows again next time.
  }
}

/**
 * Of the quiet lines a page would say, those this browser had not shown when the page opened. They
 * stay for the visit and count as shown from now.
 */
export function useQuietLines(ids: readonly string[]): string[] {
  const [before] = useState(() => new Set(shown()));
  const unseen = ids.filter((id) => !before.has(id));
  const said = unseen.join('\n');
  useEffect(() => {
    if (said) markShown(said.split('\n'));
  }, [said]);
  return unseen;
}
