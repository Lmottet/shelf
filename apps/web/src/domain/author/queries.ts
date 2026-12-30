import { keepPreviousData, useQuery, type QueryClient } from '@tanstack/react-query';

import { getAuthor, searchAuthors } from '@shelf/contract';
import type { AuthorPage } from '@shelf/contract/model';
import { authorKeys, authorQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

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

const authorQuery = (id: string) => ({
  ...authorQueryOptions(id, (signal) => unwrap(getAuthor(id, { signal }))),
  meta: { shows: [...editionSubjects], editions: (author: AuthorPage) => author.editions },
});

/** An Author and their books, by publication year then title. */
export function useAuthor(id: string) {
  return useQuery(authorQuery(id));
}

export function preloadAuthor(queryClient: QueryClient, id: string) {
  preload(queryClient, authorQuery(id));
}
