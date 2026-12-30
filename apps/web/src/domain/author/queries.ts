import { keepPreviousData, useQuery } from '@tanstack/react-query';

import { getAuthor, searchAuthors } from '@shelf/contract';
import { authorKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';

/** The Authors whose name holds the text. Blank asks nothing: the API refuses it. */
export function useAuthorSearch(text: string) {
  return useQuery({
    meta: { shows: ['author'] },
    queryKey: authorKeys.search(text),
    queryFn: ({ signal }) => unwrap(searchAuthors({ q: text }, { signal })),
    enabled: text !== '',
    placeholderData: keepPreviousData,
  });
}

/** An Author and their books, by publication year then title. */
export function useAuthor(id: string) {
  return useQuery({
    meta: { shows: [...editionSubjects] },
    queryKey: authorKeys.detail(id),
    queryFn: ({ signal }) => unwrap(getAuthor(id, { signal })),
  });
}
