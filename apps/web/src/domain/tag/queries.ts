import { useMutation, useQuery } from '@tanstack/react-query';

import { listOwnSuggestions, listTags, suggestTag } from '@shelf/contract';
import type { NewSuggestion } from '@shelf/contract/model';
import { tagKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useTags(isEnabled = true) {
  return useQuery({
    meta: { shows: ['tag', 'library-item'] },
    queryKey: tagKeys.list(),
    queryFn: ({ signal }) => unwrap(listTags({ signal })),
    enabled: isEnabled,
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
