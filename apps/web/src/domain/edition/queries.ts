import { useEffect } from 'react';

import { keepPreviousData, useMutation, useQueries, useQuery, useQueryClient, type QueryClient, type UseQueryResult } from '@tanstack/react-query';

import {
  confirmLookup,
  correctEdition,
  createEdition,
  fillEditionLength,
  getEdition,
  getEditionHolders,
  lookupIsbn,
  searchEditions,
  searchOwnedEditions,
} from '@shelf/contract';
import type {
  CorrectEdition,
  CreateManualEdition,
  Edition,
  EditionHolders,
  FoundEditions,
  LengthChange,
  LookupResult,
  OwnedEditions,
} from '@shelf/contract/model';
import { editionKeys, editionQueryOptions } from '@shelf/shared';

import { knownAuthors } from '@/domain/author/queries';
import { unwrap } from '@/libs/api';
import { heldEdition } from '@/libs/held-editions';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

import { lookupState, type Lookup } from './lookup-state';
import { isNoAnswer, isTooMany, lookupWhenItCan } from './scanned-lookup';

/**
 * No change asks a lookup again: it is rate limited, so only the User does. A change that knows the
 * new answer writes it into the cache.
 */
const lookupDeclaration = {
  shows: [],
  editions: (result: LookupResult) => (result.status === 'found' ? [result.edition] : []),
};

/** Who owns what, and who holds it, beside the books themselves. */
const holdingSubjects = ['library-item', 'loan', 'user', ...editionSubjects] as const;

/** What the sources say of an ISBN-13. Kept for the visit: a lookup is rate limited, so only the User asks again. */
const lookupQuery = (isbn: string) => ({
  meta: lookupDeclaration,
  queryKey: editionKeys.lookup(isbn),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(lookupIsbn({ isbn }, { signal })),
  staleTime: Infinity,
  retry: false,
  refetchOnReconnect: false,
  refetchOnWindowFocus: false,
});

/** A typed lookup: a refusal for too many is said, not waited out. With no ISBN, it stays `waiting`. */
export function useLookup(isbn: string | undefined): Lookup & { isAsking: boolean } {
  const query = useQuery({ ...lookupQuery(isbn ?? ''), enabled: isbn !== undefined });
  return { ...lookupState(query), isAsking: query.isFetching };
}

const scannedQuery = (isbn: string) => ({
  ...lookupQuery(isbn),
  // Said again for `libs/declarations.test.ts`, which reads the source and not what is spread.
  meta: lookupDeclaration,
  // A book found stays as it is: a change elsewhere must not look the whole list up again, under the limit.
  staleTime: (query: { state: { data?: LookupResult } }) => (query.state.data?.status === 'found' ? ('static' as const) : Infinity),
  queryFn: ({ signal }: { signal: AbortSignal }) => lookupWhenItCan(isbn, signal),
  // A request lost on a weak signal is made again when it returns.
  refetchOnReconnect: (query: { state: { error: Error | null } }) => isNoAnswer(query.state.error),
});

/**
 * A scanned book never fails for being too many. It can be refused all the same, having joined a
 * typed lookup of its ISBN already on its way: it is then asked again, to wait its turn.
 */
function useAskAgain(queries: readonly UseQueryResult<LookupResult>[]) {
  useEffect(() => {
    for (const query of queries) {
      if (isTooMany(query.error) && !query.isFetching) void query.refetch({ cancelRefetch: false });
    }
  });
}

/** A scanned book's lookup: until it is asked again, a refusal is still waiting. */
function scannedState(query: UseQueryResult<LookupResult>): Lookup {
  const lookup = lookupState(query);
  return lookup.state === 'failed' && isTooMany(lookup.error) ? { state: 'waiting', lookAgain: lookup.lookAgain } : lookup;
}

export function useScannedLookup(isbn: string): Lookup {
  const query = useQuery(scannedQuery(isbn));
  useAskAgain([query]);
  return scannedState(query);
}

/** One lookup for each scanned ISBN, in their order. */
export function useScannedLookups(isbns: readonly string[]): Lookup[] {
  const queries = useQueries({ queries: isbns.map((isbn) => scannedQuery(isbn)) });
  useAskAgain(queries);
  return queries.map((query) => scannedState(query));
}

/** "Try again" after "not found": asks the providers, whatever they last said. */
export function useLookupAfresh(isbn: string) {
  const queryClient = useQueryClient();
  return useMutation({
    // A read: its answer goes into the lookup's.
    meta: { modifies: [] },
    mutationFn: () => unwrap(lookupIsbn({ isbn, bypass_miss_cache: true })),
    onSuccess: (result) => queryClient.setQueryData<LookupResult>(editionKeys.lookup(isbn), result),
  });
}

/** Saves the book only Google Books knows. The lookup then answers with it, so that it is confirmed once. */
export function useConfirmLookup() {
  const queryClient = useQueryClient();
  return useMutation({
    // The book saved brings its Authors and Series.
    meta: { modifies: [...editionSubjects] },
    mutationFn: (isbn: string) => unwrap(confirmLookup({ isbn })),
    onSuccess: (edition, isbn) => {
      queryClient.setQueryData<LookupResult>(editionKeys.lookup(isbn), { status: 'found', edition, source: edition.source });
    },
  });
}

/** Creates a book typed by hand. */
export function useCreateEdition() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['edition', 'author'] },
    mutationFn: async (edition: CreateManualEdition) =>
      unwrap(createEdition(edition.authors ? { ...edition, authors: await knownAuthors(edition.authors) } : edition)),
    onSuccess: (edition) => {
      if (!edition.isbn13) return;
      queryClient.setQueryData<LookupResult>(
        editionKeys.lookup(edition.isbn13),
        (held) => held && { status: 'found', edition, source: edition.source },
      );
    },
  });
}

/** The books Hexbound has whose title and Authors hold every word, or the one with that ISBN. Blank finds none. */
export function useEditionSearch(text: string, { isReadOnReturn = false, keepsPrevious = false } = {}) {
  return useQuery({
    // For a search whose book may have been added in another tab meanwhile.
    refetchOnWindowFocus: isReadOnReturn ? 'always' : true,
    meta: { shows: [...editionSubjects], editions: (found: FoundEditions) => found.editions },
    queryKey: editionKeys.search(text),
    queryFn: ({ signal }) => unwrap(searchEditions({ q: text }, { signal })),
    enabled: text !== '',
    placeholderData: keepsPrevious ? keepPreviousData : undefined,
  });
}

/** The books someone owns that the text finds, with their owners. What it found stays up while the next text is asked. */
export function useOwnedSearch(text: string) {
  return useQuery({
    meta: { shows: [...holdingSubjects], editions: (owned: OwnedEditions) => owned.editions.map((one) => one.edition) },
    queryKey: editionKeys.owned(text),
    queryFn: ({ signal }) => unwrap(searchOwnedEditions({ q: text }, { signal })),
    enabled: text !== '',
    placeholderData: keepPreviousData,
  });
}

/** An Admin's correction of a book, for everyone. It may create Authors. */
export function useCorrectEdition(editionId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['edition', 'author'] },
    mutationFn: async (change: CorrectEdition) =>
      unwrap(correctEdition(editionId, change.authors ? { ...change, authors: await knownAuthors(change.authors) } : change)),
    onSuccess: async (edition) => {
      await queryClient.cancelQueries({ queryKey: editionKeys.detail(editionId) });
      queryClient.setQueryData<Edition>(editionKeys.detail(editionId), edition);
      // A lookup is never asked again: it is told what the book now says.
      if (edition.isbn13) {
        queryClient.setQueryData<LookupResult>(
          editionKeys.lookup(edition.isbn13),
          (held) => held && { status: 'found', edition, source: edition.source },
        );
      }
    },
  });
}

/** Asks which Editions have an ISBN, once, for a create the API refused. */
export function useFindByIsbn() {
  // A search, made once: it changes nothing.
  return useMutation({
    meta: { modifies: [] },
    mutationFn: (isbn: string) => unwrap(searchEditions({ q: isbn })),
  });
}

/** Who holds an Edition. */
export function useHolders(editionId: string) {
  return useQuery({
    meta: { shows: [...holdingSubjects], editions: (holders: EditionHolders) => holders.same_tome.map((one) => one.edition) },
    queryKey: editionKeys.holders(editionId),
    queryFn: ({ signal }) => unwrap(getEditionHolders(editionId, { signal })),
  });
}

const editionQuery = (editionId: string) => ({
  ...editionQueryOptions(editionId, (signal) => unwrap(getEdition(editionId, { signal }))),
  meta: { shows: [...editionSubjects], editions: (edition: Edition) => [edition] },
});

/** One Edition. Drawn at once from a copy another answer holds, while the read confirms it. */
export function useEdition(editionId: string) {
  const queryClient = useQueryClient();
  return useQuery({ ...editionQuery(editionId), placeholderData: () => heldEdition(queryClient, editionId) });
}

/** A held copy is enough to show the book: its page reads it again on opening. */
export function preloadEdition(queryClient: QueryClient, editionId: string) {
  if (!heldEdition(queryClient, editionId)) preload(queryClient, editionQuery(editionId));
}

/** Fills a Length nobody had given. */
export function useFillLength(editionId: string) {
  return useMutation({
    meta: { modifies: ['edition'], awaited: true },
    mutationFn: (length: LengthChange) => unwrap(fillEditionLength(editionId, length)),
  });
}
