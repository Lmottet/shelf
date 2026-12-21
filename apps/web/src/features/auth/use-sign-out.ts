import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';

import { logout } from '@shelf/contract';
import { ApiError } from '@shelf/shared';

import { unwrap } from '@/lib/api';

/**
 * Signs the User out: the API revokes the Session and clears its cookie, then the app forgets
 * every cached answer (the next person on this browser sees nothing) and shows /login.
 */
export function useSignOut() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();

  const leave = async () => {
    queryClient.clear();
    await navigate({ to: '/login', replace: true });
  };

  return useMutation({
    mutationFn: () => unwrap(logout()),
    onSuccess: leave,
    // A 401 means the Session is already gone: signed out all the same.
    onError: (error) => (error instanceof ApiError && error.status === 401 ? leave() : undefined),
  });
}
