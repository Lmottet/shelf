import { useMutation, useQueryClient } from '@tanstack/react-query';

import { updateMe } from '@shelf/contract';
import { meKeys, type Language } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/**
 * Saves the name other Users see, with the language on screen: Me's is only a default until then.
 * `shown` is asked again once saved, for a language switched meanwhile.
 */
async function saveDisplayName(displayName: string, shown: () => Language) {
  const language = shown();
  const saved = await unwrap(updateMe({ display_name: displayName, language }));
  const now = shown();
  return now === language ? saved : unwrap(updateMe({ language: now }));
}

/** Saves the display name, and shows the User as saved. */
export function useSaveDisplayName(shown: () => Language) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (displayName: string) => saveDisplayName(displayName, shown),
    // Before the caller's own, so that the guard finds the name on the way out.
    onSuccess: (saved) => {
      queryClient.setQueryData(meKeys.detail(), saved);
    },
  });
}
