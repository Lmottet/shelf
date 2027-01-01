import type { QueryClient } from '@tanstack/react-query';

import type { EditionsHeld } from './held-editions';

/**
 * What the API holds, by the names of GLOSSARY.md. A query declares the subjects its answer shows,
 * a mutation the subjects it modifies, both in their `meta`: a change never names a query.
 */
export type Subject =
  | 'answer'
  | 'author'
  | 'birthday'
  | 'blog-post'
  | 'club'
  | 'command-reply'
  | 'discord-link'
  | 'edition'
  | 'guild'
  | 'invitation'
  | 'library-item'
  | 'loan'
  | 'meeting'
  | 'progress-entry'
  | 'quote'
  | 'random-reply'
  | 'reading'
  | 'reading-goal'
  | 'series'
  | 'session'
  | 'sitting'
  | 'song'
  | 'tag'
  | 'tag-suggestion'
  | 'trigger'
  | 'user';

/** What an answer that holds an Edition shows: its Authors and Series come with it. */
export const editionSubjects = ['edition', 'author', 'series'] as const satisfies readonly Subject[];

// Type aliases, not interfaces: `Register` takes only what fits `Record<string, unknown>`.
/* eslint-disable @typescript-eslint/consistent-type-definitions */
export type QueryDeclaration = {
  /** Empty for an answer that no change may ask again: say why where it is written. */
  shows: readonly Subject[];
  /** Where the answer holds whole Editions, if it does (`./held-editions`). */
  editions?: EditionsHeld;
};

export type MutationDeclaration = {
  /** Empty for a call that changes nothing. */
  modifies: readonly Subject[];
  /** The change stays pending until what it modified, and is on screen, has been read again. */
  awaited?: boolean;
};
/* eslint-enable @typescript-eslint/consistent-type-definitions */

declare module '@tanstack/react-query' {
  interface Register {
    queryMeta: QueryDeclaration;
    mutationMeta: MutationDeclaration;
  }
}

/**
 * Invalidates every query that shows a subject the change modifies. In one call, so that a query
 * showing several of them is asked once. Returns the reads to wait for, if the change waits.
 */
export function invalidateModified(queryClient: QueryClient, declared: MutationDeclaration | undefined): Promise<void> | undefined {
  const modified = new Set(declared?.modifies);
  if (modified.size === 0) return undefined;
  const done = queryClient.invalidateQueries({
    predicate: (query) => query.meta?.shows.some((subject) => modified.has(subject)) ?? false,
  });
  return declared?.awaited ? done : undefined;
}
