import { keepPreviousData, useMutation, useQueries, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  confirmLookup,
  createEdition,
  fillEditionLength,
  getEdition,
  getEditionHolders,
  lookupIsbn,
  searchEditions,
  searchOwnedEditions,
} from '@shelf/contract';
import type { CreateManualEdition, LengthChange, LookupResult } from '@shelf/contract/model';
import { editionKeys, libraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

import { isNoAnswer, lookupWhenItCan, scannedLookup } from './scanned-lookup';

/** What the sources say of an ISBN-13. Kept for the visit: a lookup is rate limited, so only the User asks again. */
const lookupQuery = (isbn: string) => ({
  queryKey: editionKeys.lookup(isbn),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(lookupIsbn({ isbn }, { signal })),
  staleTime: Infinity,
  retry: false,
  refetchOnReconnect: false,
  refetchOnWindowFocus: false,
});

export function useLookup(isbn: string | undefined) {
  return useQuery({ ...lookupQuery(isbn ?? ''), enabled: isbn !== undefined });
}

const scannedQuery = (isbn: string) => ({
  ...lookupQuery(isbn),
  // A book found stays as it is: a change elsewhere must not look the whole list up again, under the limit.
  staleTime: (query: { state: { data?: LookupResult } }) => (query.state.data?.status === 'found' ? ('static' as const) : Infinity),
  queryFn: ({ signal }: { signal: AbortSignal }) => lookupWhenItCan(isbn, signal),
  // A request lost on a weak signal is made again when it returns.
  refetchOnReconnect: (query: { state: { error: Error | null } }) => isNoAnswer(query.state.error),
});

export function useScannedLookup(isbn: string) {
  return scannedLookup(useQuery(scannedQuery(isbn)));
}

/** One lookup for each scanned ISBN, in their order. */
export function useScannedLookups(isbns: readonly string[]) {
  return useQueries({ queries: isbns.map((isbn) => scannedQuery(isbn)) }).map((query) => scannedLookup(query));
}

/** "Try again" after "not found": asks the providers, whatever they last said. */
export function useLookupAfresh(isbn: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(lookupIsbn({ isbn, bypass_miss_cache: true })),
    onSuccess: (result) => queryClient.setQueryData<LookupResult>(editionKeys.lookup(isbn), result),
  });
}

/** Saves the book only Google Books knows. The lookup then answers with it, so that it is confirmed once. */
export function useConfirmLookup() {
  const queryClient = useQueryClient();
  return useMutation({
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
    mutationFn: (edition: CreateManualEdition) => unwrap(createEdition(edition)),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: editionKeys.all }),
  });
}

/** The books Hexbound has whose title and Authors hold every word, or the one with that ISBN. Blank finds none. */
export function useEditionSearch(text: string) {
  return useQuery({
    queryKey: editionKeys.search(text),
    queryFn: ({ signal }) => unwrap(searchEditions({ q: text }, { signal })),
    enabled: text !== '',
  });
}

/** The books someone owns that the text finds, with their owners. What it found stays up while the next text is asked. */
export function useOwnedSearch(text: string) {
  return useQuery({
    queryKey: editionKeys.owned(text),
    queryFn: ({ signal }) => unwrap(searchOwnedEditions({ q: text }, { signal })),
    enabled: text !== '',
    placeholderData: keepPreviousData,
  });
}

/** Asks which Editions have an ISBN, once, for a create the API refused. */
export function useFindByIsbn() {
  return useMutation({ mutationFn: (isbn: string) => unwrap(searchEditions({ q: isbn })) });
}

/** Who holds an Edition. */
export function useHolders(editionId: string) {
  return useQuery({
    queryKey: editionKeys.holders(editionId),
    queryFn: ({ signal }) => unwrap(getEditionHolders(editionId, { signal })),
  });
}

export function useEdition(editionId: string) {
  return useQuery({ queryKey: editionKeys.detail(editionId), queryFn: ({ signal }) => unwrap(getEdition(editionId, { signal })) });
}

/** Fills a Length nobody had given. */
export function useFillLength(editionId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (length: LengthChange) => unwrap(fillEditionLength(editionId, length)),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: editionKeys.detail(editionId) }),
        queryClient.invalidateQueries({ queryKey: libraryKeys.all }),
      ]),
  });
}
