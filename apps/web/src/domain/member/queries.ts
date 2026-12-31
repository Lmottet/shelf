import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { changeUserEmail, disableUser, enableUser, listUserNames, listUsers, removeUser } from '@shelf/contract';
import { meKeys, userKeys } from '@shelf/shared';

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

/** The members to choose from: everyone but you. */
export function useOtherMembers(isEnabled = true) {
  const queryClient = useQueryClient();
  const query = useMemberNames(isEnabled);
  const me = queryClient.getQueryData(meKeys.detail())?.id;
  return { query, members: (query.data ?? []).filter((user) => user.id !== me) };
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

/** Disables a member, which ends their Sessions, or enables them again. */
export function useSetMemberDisabled() {
  return useMutation({
    // Meetings stop waiting for a disabled member's Answer.
    meta: { modifies: ['user', 'answer'], awaited: true },
    mutationFn: ({ id, disabled }: { id: string; disabled: boolean }) => unwrap(disabled ? disableUser(id) : enableUser(id)),
  });
}

/** Moves a member to the Google account of another address: their Discord link goes. */
export function useChangeMemberEmail() {
  return useMutation({
    meta: { modifies: ['user', 'discord-link'], awaited: true },
    mutationFn: ({ id, email }: { id: string; email: string }) => unwrap(changeUserEmail(id, { email })),
  });
}
