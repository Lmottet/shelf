import type { QueryClient } from '@tanstack/react-query';

import type { Edition } from '@shelf/contract/model';

/**
 * The whole Editions an answer holds, which its query declares in `meta.editions`, typed with what
 * it answers: `(page: AuthorPage) => page.editions`.
 */
export type EditionsHeld = (answer: never) => readonly Edition[];

/**
 * The Edition as the most recently read answer that holds it has it: enough to draw a book while it
 * is read again.
 */
export function heldEdition(queryClient: QueryClient, id: string): Edition | undefined {
  let held: Edition | undefined;
  let heldAt = 0;
  for (const { meta, state } of queryClient.getQueryCache().getAll()) {
    if (state.data === undefined || state.dataUpdatedAt < heldAt) continue;
    // Its own query's picker, so the data is of the type the picker takes.
    const edition = meta?.editions?.(state.data as never).find((other) => other.id === id);
    if (!edition) continue;
    held = edition;
    heldAt = state.dataUpdatedAt;
  }
  return held;
}
