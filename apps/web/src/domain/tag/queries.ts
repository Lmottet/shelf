import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { listOwnSuggestions, listTags, suggestTag } from '@shelf/contract';
import type { NewSuggestion } from '@shelf/contract/model';
import { tagKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useTags(isEnabled = true) {
  return useQuery({ queryKey: tagKeys.list(), queryFn: ({ signal }) => unwrap(listTags({ signal })), enabled: isEnabled });
}

export function useOwnSuggestions() {
  return useQuery({ queryKey: tagKeys.ownSuggestions(), queryFn: ({ signal }) => unwrap(listOwnSuggestions({ signal })) });
}

export function useSuggestTag() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (suggestion: NewSuggestion) => unwrap(suggestTag(suggestion)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: tagKeys.ownSuggestions() }),
  });
}
