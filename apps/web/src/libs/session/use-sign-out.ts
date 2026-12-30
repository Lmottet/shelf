import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';

import { endSession, revokeAllSessions, revokeSession } from '@/libs/session/session';

/** Signs the User out: the API revokes the Session, then the app forgets it and shows /login. */
export function useSignOut() {
  const queryClient = useQueryClient();
  const router = useRouter();

  return useMutation({
    // The whole cache goes with the Session.
    meta: { modifies: [] },
    mutationFn: revokeSession,
    onSuccess: () => endSession(router, queryClient),
  });
}

/** Signs the User out on every device, then here. */
export function useSignOutEverywhere() {
  const queryClient = useQueryClient();
  const router = useRouter();

  return useMutation({
    // The whole cache goes with the Session.
    meta: { modifies: [] },
    mutationFn: revokeAllSessions,
    onSuccess: () => endSession(router, queryClient),
  });
}
