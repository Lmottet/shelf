import { keepPreviousData, useMutation, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';

import { deleteAuthor, getAuthor, mergeAuthor, renameAuthor, searchAuthors } from '@shelf/contract';
import type { AuthorPage, AuthorRef } from '@shelf/contract/model';
import { authorKeys, authorQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';
import { fold } from '@/utils/fold';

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

/** A name as compared: accents, case and spacing aside. */
const comparable = (name: string) => fold(name).trim().replaceAll(/\s+/g, ' ');

/**
 * The Authors as a save sends them: a name typed that an Author already has is that Author, so that
 * they are not created twice. Asked at the save, whatever the suggestions had answered by then.
 */
export function knownAuthors<Input extends { id: string } | { name: string }>(authors: readonly Input[]) {
  return Promise.all(
    authors.map(async (author) => {
      if (!('name' in author)) return author;
      const found = await unwrap(searchAuthors({ q: author.name }));
      const same = found.find((other) => comparable(other.name) === comparable(author.name));
      return same ? { id: same.id } : author;
    }),
  );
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

/** Renames an Author on every book that lists them. The new name shows at once. */
export function useRenameAuthor(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['author'] },
    mutationFn: (name: string) => unwrap(renameAuthor(id, { name })),
    onSuccess: async ({ name }) => {
      await queryClient.cancelQueries({ queryKey: authorKeys.detail(id) });
      queryClient.setQueryData<AuthorPage>(authorKeys.detail(id), (held) => held && { ...held, name });
    },
  });
}

/**
 * Forgets an Author who is gone. `leave` runs first, so that their page is off the screen before
 * it could read them again and find nothing.
 */
function useForgetAuthor(id: string) {
  const queryClient = useQueryClient();
  const searches = { queryKey: authorKeys.searches() };
  return async (leave: () => Promise<unknown>) => {
    await queryClient.cancelQueries(searches);
    await leave();
    queryClient.setQueriesData<AuthorRef[]>(searches, (held) => held?.filter((author) => author.id !== id));
    queryClient.removeQueries({ queryKey: authorKeys.detail(id) });
  };
}

/** Moves this Author's books to `into`, who stays. */
export function useMergeAuthor(id: string, leave: (into: string) => Promise<unknown>) {
  const forget = useForgetAuthor(id);
  return useMutation({
    meta: { modifies: ['author'] },
    mutationFn: (into: string) => unwrap(mergeAuthor(id, { into })),
    onSuccess: (survivor) => forget(() => leave(survivor.id)),
  });
}

/** Deletes an Author no book lists. */
export function useDeleteAuthor(id: string, leave: () => Promise<unknown>) {
  const forget = useForgetAuthor(id);
  return useMutation({
    meta: { modifies: ['author'] },
    mutationFn: async () => {
      await unwrap(deleteAuthor(id));
    },
    onSuccess: () => forget(leave),
  });
}
