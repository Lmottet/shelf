import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  acceptSuggestion,
  createTag,
  deleteTag,
  listOwnSuggestions,
  listPendingSuggestions,
  listTags,
  rejectSuggestion,
  suggestTag,
  updateTag,
} from '@shelf/contract';
import type { AcceptSuggestion, NewSuggestion, NewTag, UpdateTag } from '@shelf/contract/model';
import { tagKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

const tagsQuery = {
  meta: { shows: ['tag', 'library-item'] as const },
  queryKey: tagKeys.list(),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listTags({ signal })),
};

export function useTags(isEnabled = true) {
  return useQuery({ ...tagsQuery, enabled: isEnabled });
}

/** The Tags as they are now, for what is decided at a press. */
export function useReadTags() {
  const queryClient = useQueryClient();
  return () => queryClient.query({ ...tagsQuery, staleTime: 0 });
}

export function useCreateTag() {
  return useMutation({
    meta: { modifies: ['tag'], awaited: true },
    mutationFn: (tag: NewTag) => unwrap(createTag(tag)),
  });
}

export function useUpdateTag() {
  return useMutation({
    meta: { modifies: ['tag'], awaited: true },
    mutationFn: ({ id, changes }: { id: string; changes: UpdateTag }) => unwrap(updateTag(id, changes)),
  });
}

export function useDeleteTag() {
  return useMutation({
    meta: { modifies: ['tag'], awaited: true },
    mutationFn: (id: string) => unwrap(deleteTag(id)),
  });
}

export function useOwnSuggestions() {
  return useQuery({
    meta: { shows: ['tag-suggestion'] },
    queryKey: tagKeys.ownSuggestions(),
    queryFn: ({ signal }) => unwrap(listOwnSuggestions({ signal })),
  });
}

export function useSuggestTag() {
  return useMutation({
    meta: { modifies: ['tag-suggestion'], awaited: true },
    mutationFn: (suggestion: NewSuggestion) => unwrap(suggestTag(suggestion)),
  });
}

/** The Suggestions an Admin has not decided yet, oldest first. */
export function usePendingSuggestions() {
  return useQuery({
    meta: { shows: ['tag-suggestion'] },
    queryKey: tagKeys.pendingSuggestions(),
    queryFn: ({ signal }) => unwrap(listPendingSuggestions({ signal })),
  });
}

export function useAcceptSuggestion() {
  return useMutation({
    meta: { modifies: ['tag', 'tag-suggestion'], awaited: true },
    mutationFn: ({ id, tag }: { id: string; tag: AcceptSuggestion }) => unwrap(acceptSuggestion(id, tag)),
  });
}

export function useRejectSuggestion() {
  return useMutation({
    meta: { modifies: ['tag-suggestion'], awaited: true },
    mutationFn: (id: string) => unwrap(rejectSuggestion(id)),
  });
}
