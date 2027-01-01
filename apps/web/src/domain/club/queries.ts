import { useMutation, useQuery } from '@tanstack/react-query';

import {
  acceptClubInvitation,
  addClubOrganiser,
  cancelClubInvitation,
  createBookClub,
  declineClubInvitation,
  deleteBookClub,
  getBookClub,
  grantOrganiser,
  inviteToBookClub,
  listAllBookClubs,
  listBookClubs,
  listInvitableUsers,
  listOwnClubInvitations,
  removeClubOrganiser,
  removeFromBookClub,
  renameBookClub,
  revokeOrganiser,
} from '@shelf/contract';
import { clubKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import type { Subject } from '@/libs/invalidation';

const shows = ['club', 'user'] as const;

/** Joining or leaving a club changes the Circle, and so whose books and names can be read. */
const circleSubjects: readonly Subject[] = ['club', 'meeting', 'answer', 'user', 'library-item', 'loan'];

/** Your Book clubs. */
export function useClubs() {
  return useQuery({ meta: { shows }, queryKey: clubKeys.list(), queryFn: ({ signal }) => unwrap(listBookClubs({ signal })) });
}

export function useClub(id: string) {
  return useQuery({ meta: { shows }, queryKey: clubKeys.detail(id), queryFn: ({ signal }) => unwrap(getBookClub(id, { signal })) });
}

/** The Book clubs asking you to join. */
export function useClubInvitations() {
  return useQuery({
    meta: { shows },
    queryKey: clubKeys.invitations(),
    queryFn: ({ signal }) => unwrap(listOwnClubInvitations({ signal })),
  });
}

/** Whom an Organiser of the club may still invite. */
export function useInvitableUsers(id: string, isEnabled: boolean) {
  return useQuery({
    meta: { shows },
    queryKey: clubKeys.invitable(id),
    queryFn: ({ signal }) => unwrap(listInvitableUsers(id, { signal })),
    enabled: isEnabled,
  });
}

/** Every Book club: Admins only. */
export function useAllClubs() {
  return useQuery({ meta: { shows }, queryKey: clubKeys.admin(), queryFn: ({ signal }) => unwrap(listAllBookClubs({ signal })) });
}

export function useCreateClub() {
  return useMutation({
    meta: { modifies: circleSubjects, awaited: true },
    mutationFn: (name: string) => unwrap(createBookClub({ name })),
  });
}

export function useRenameClub(id: string) {
  return useMutation({
    meta: { modifies: ['club', 'meeting', 'guild'], awaited: true },
    mutationFn: (name: string) => unwrap(renameBookClub(id, { name })),
  });
}

/** `leave` runs before the page could read the club again and find nothing. */
export function useDeleteClub(id: string, leave: () => Promise<unknown>) {
  return useMutation({
    meta: { modifies: [...circleSubjects, 'guild'] },
    mutationFn: async () => {
      await unwrap(deleteBookClub(id));
    },
    onSuccess: leave,
  });
}

export function useInvite(id: string) {
  return useMutation({
    meta: { modifies: ['club'], awaited: true },
    mutationFn: (userId: string) => unwrap(inviteToBookClub(id, { user_id: userId })),
  });
}

export function useCancelInvitation(id: string) {
  return useMutation({
    meta: { modifies: ['club'], awaited: true },
    mutationFn: (userId: string) => unwrap(cancelClubInvitation(id, userId)),
  });
}

export function useAnswerInvitation(clubId: string) {
  return useMutation({
    meta: { modifies: circleSubjects, awaited: true },
    mutationFn: async (isAccepted: boolean) => {
      await unwrap(isAccepted ? acceptClubInvitation(clubId) : declineClubInvitation(clubId));
    },
  });
}

/** Removes someone from the club; `leave` runs when that someone is you. */
export function useRemoveFromClub(id: string, leave?: () => Promise<unknown>) {
  return useMutation({
    meta: { modifies: circleSubjects },
    mutationFn: async (userId: string) => {
      await unwrap(removeFromBookClub(id, userId));
    },
    onSuccess: leave,
  });
}

export function useSetClubOrganiser(id: string) {
  return useMutation({
    meta: { modifies: ['club', 'meeting'], awaited: true },
    mutationFn: ({ userId, organiser }: { userId: string; organiser: boolean }) =>
      unwrap(organiser ? addClubOrganiser(id, userId) : removeClubOrganiser(id, userId)),
  });
}

/** Whether a member may create Book clubs: Admins only. */
export function useSetOrganiserPermission() {
  return useMutation({
    meta: { modifies: ['user', 'club', 'meeting'], awaited: true },
    mutationFn: async ({ userId, organiser }: { userId: string; organiser: boolean }) => {
      await unwrap(organiser ? grantOrganiser(userId) : revokeOrganiser(userId));
    },
  });
}
