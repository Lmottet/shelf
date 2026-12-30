import { useMutation, useQuery } from '@tanstack/react-query';

import { createInvitation, listInvitations, revokeInvitation } from '@shelf/contract';
import { invitationKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** Every Invitation, the accepted and revoked ones too, newest first: Admins only. */
export function useInvitations() {
  return useQuery({
    meta: { shows: ['invitation'] },
    queryKey: invitationKeys.all(),
    queryFn: ({ signal }) => unwrap(listInvitations({ signal })),
  });
}

// Both changes read the members again too: a refusal can mean the person has just joined, and what
// the page says of it is read from the two lists.

export function useInvite() {
  return useMutation({
    meta: { modifies: ['invitation', 'user'], awaited: true },
    mutationFn: (email: string) => unwrap(createInvitation({ email })),
  });
}

export function useRevokeInvitation() {
  return useMutation({
    meta: { modifies: ['invitation', 'user'], awaited: true },
    mutationFn: (id: string) => unwrap(revokeInvitation(id)),
  });
}
