import { useMutation, useQuery } from '@tanstack/react-query';

import { listUserNames, listUsers, removeUser } from '@shelf/contract';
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

/** Removes a member and all that is theirs: their Invitation is revoked and their Loans change. */
export function useRemoveMember() {
  return useMutation({
    meta: {
      modifies: [
        'user',
        'invitation',
        'library-item',
        'reading',
        'progress-entry',
        'sitting',
        'quote',
        'loan',
        'reading-goal',
        'answer',
        'tag-suggestion',
      ],
      awaited: true,
    },
    mutationFn: (id: string) => unwrap(removeUser(id)),
  });
}
