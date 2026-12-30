import { useQuery } from '@tanstack/react-query';

import { listUserNames } from '@shelf/contract';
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
