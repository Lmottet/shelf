import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';

import { listSessions, revokeSession, updateMe } from '@shelf/contract';
import type { SessionInfo } from '@shelf/contract/model';
import { isNotFound, meKeys, sessionKeys, sessionsQueryOptions, type Language } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import type { QueryDeclaration } from '@/libs/invalidation';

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
    meta: { modifies: ['user'] },
    mutationFn: (displayName: string) => saveDisplayName(displayName, shown),
    // Before the caller's own, so that the guard finds the name on the way out.
    onSuccess: (saved) => {
      queryClient.setQueryData(meKeys.detail(), saved);
    },
  });
}

/**
 * Changes the name of a User who has one, and nothing else: a language switch still on its way is
 * not undone. The guard runs again, so that the header shows the new name.
 */
export function useRenameMe() {
  const queryClient = useQueryClient();
  const router = useRouter();
  return useMutation({
    meta: { modifies: ['user'] },
    mutationFn: (displayName: string) => unwrap(updateMe({ display_name: displayName })),
    onSuccess: async (saved) => {
      queryClient.setQueryData(meKeys.detail(), (shown) => shown && { ...shown, display_name: saved.display_name });
      await router.invalidate();
    },
  });
}

const sessions = {
  ...sessionsQueryOptions((signal) => unwrap(listSessions({ signal }))),
  meta: { shows: ['session'] } satisfies QueryDeclaration,
};

export function useSessions() {
  return useQuery(sessions);
}

/** Signs one other Session out, which then leaves the list. */
export function useRevokeSession() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['session'] },
    mutationFn: async (id: string) => {
      try {
        await unwrap(revokeSession(id));
      } catch (error) {
        // Already gone: signed out from there, or expired.
        if (!isNotFound(error)) throw error;
      }
    },
    onSuccess: async (_, id) => {
      // A refetch begun before could answer later, with the Session still in it.
      await queryClient.cancelQueries({ queryKey: sessionKeys.list() });
      queryClient.setQueryData(sessionKeys.list(), (held: SessionInfo[] | undefined) => held?.filter((session) => session.id !== id));
    },
  });
}
