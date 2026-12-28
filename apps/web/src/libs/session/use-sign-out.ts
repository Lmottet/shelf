import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';

import { endSession, revokeSession } from '@/libs/session/session';

/** Signs the User out: the API revokes the Session, then the app forgets it and shows /login. */
export function useSignOut() {
  const queryClient = useQueryClient();
  const router = useRouter();

  return useMutation({
    mutationFn: revokeSession,
    onSuccess: () => endSession(router, queryClient),
  });
}
