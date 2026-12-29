import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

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

/** What the sources say of an ISBN-13. Kept for the visit: a lookup is rate limited, so only the User asks again. */
export function useLookup(isbn: string | undefined) {
  return useQuery({
    queryKey: editionKeys.lookup(isbn ?? ''),
    queryFn: ({ signal }) => unwrap(lookupIsbn({ isbn: isbn ?? '' }, { signal })),
    enabled: isbn !== undefined,
    staleTime: Infinity,
    retry: false,
    refetchOnReconnect: false,
    refetchOnWindowFocus: false,
  });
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
export function useConfirmLookup(isbn: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(confirmLookup({ isbn })),
    onSuccess: (edition) => {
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
