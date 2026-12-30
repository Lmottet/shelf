import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { cancelDiscordLink, confirmDiscordLink, deleteOwnDiscordLink, getOwnDiscordLink, previewDiscordLink } from '@shelf/contract';
import { discordLinkKeys, isNotFound, ownDiscordLinkQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import type { QueryDeclaration } from '@/libs/invalidation';
import { forgetLinkRequest } from '@/libs/link-request';

const ownLink = {
  ...ownDiscordLinkQueryOptions(async (signal) => {
    try {
      return await unwrap(getOwnDiscordLink({ signal }));
    } catch (error) {
      // No link: the API answers 404.
      if (isNotFound(error)) return null;
      throw error;
    }
  }),
  meta: { shows: ['discord-link'] } satisfies QueryDeclaration,
};

export function useOwnDiscordLink() {
  return useQuery(ownLink);
}

export function useUnlinkDiscord() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['discord-link'] },
    mutationFn: async () => {
      try {
        await unwrap(deleteOwnDiscordLink());
      } catch (error) {
        // Already gone: /unlink on Discord, or another tab.
        if (!isNotFound(error)) throw error;
      }
    },
    onSuccess: async () => {
      // A refetch begun before could answer later, with the old link.
      await queryClient.cancelQueries({ queryKey: discordLinkKeys.own() });
      queryClient.setQueryData(discordLinkKeys.own(), null);
    },
  });
}

/** Forgets the request once it is over: expired, used, replaced and cancelled ones all answer 404. */
async function spending<T>(call: Promise<T>): Promise<T> {
  try {
    const answer = await call;
    forgetLinkRequest();
    return answer;
  } catch (error) {
    if (isNotFound(error)) forgetLinkRequest();
    throw error;
  }
}

/** Who a `/link` address is from, with what confirms or cancels it. */
export function useLinkRequest(token: string) {
  const queryClient = useQueryClient();
  const preview = useQuery({
    // No change asks it again: once confirmed it answers 404, which would replace the success screen.
    meta: { shows: [] },
    queryKey: discordLinkKeys.request(token),
    queryFn: async ({ signal }) => {
      try {
        return await unwrap(previewDiscordLink({ token }, { signal }));
      } catch (error) {
        if (isNotFound(error)) forgetLinkRequest();
        throw error;
      }
    },
    staleTime: Infinity,
    // Back from the profile, where the User may have unlinked.
    refetchOnMount: 'always',
  });
  const confirm = useMutation({
    meta: { modifies: ['discord-link'] },
    mutationFn: () => spending(unwrap(confirmDiscordLink({ token }))),
    // The profile must not show what it read before.
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: discordLinkKeys.own() });
    },
    // Linked meanwhile: show which side.
    onError: (error) => (isNotFound(error) ? undefined : preview.refetch()),
  });
  // The request is thrown away: nothing was linked, so nothing shown changes.
  const cancel = useMutation({ meta: { modifies: [] }, mutationFn: () => spending(unwrap(cancelDiscordLink({ token }))) });
  return { preview, confirm, cancel };
}
