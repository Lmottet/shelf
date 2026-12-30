import { useQuery } from '@tanstack/react-query';

import { listUserNames, listUsers } from '@shelf/contract';
import { userKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** Every member by name. */
export function useMemberNames(isEnabled = true) {
  return useQuery({
    meta: { shows: ['user'] },
    queryKey: userKeys.names(),
    queryFn: ({ signal }) => unwrap(listUserNames({ signal })),
    enabled: isEnabled,
  });
}

/** Every User, with their email: Admins only. */
export function useUsers(isEnabled = true) {
  return useQuery({
    meta: { shows: ['user'] },
    queryKey: userKeys.all(),
    queryFn: ({ signal }) => unwrap(listUsers({ signal })),
    enabled: isEnabled,
  });
}
