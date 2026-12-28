import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { deleteGuild, endSilence, listGuildChannels, listGuilds, resetNextSong, updateGuild, type Guild, type UpdateGuild } from '@shelf/contract';
import { discordContentKeys, guildChannelsQueryOptions, guildKeys, guildsQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useGuilds() {
  return useQuery(guildsQueryOptions((signal) => unwrap(listGuilds({ signal }))));
}

/** The channels Discord says the bot can post in right now. */
export function useGuildChannels(guildId: string) {
  return useQuery(guildChannelsQueryOptions(guildId, (signal) => unwrap(listGuildChannels(guildId, { signal }))));
}

function useShowSaved() {
  const queryClient = useQueryClient();
  return async (saved: Guild) => {
    // A refetch begun while saving could answer later, with the old settings.
    await queryClient.cancelQueries({ queryKey: guildKeys.list() });
    queryClient.setQueryData(guildKeys.list(), (guilds) => guilds?.map((other) => (other.id === saved.id ? saved : other)));
  };
}

/** Saved at once. One change at a time, so that a late answer cannot undo a newer one. */
export function useUpdateGuild(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (change: UpdateGuild) => unwrap(updateGuild(guildId, change)),
    onMutate: () => queryClient.cancelQueries({ queryKey: guildKeys.list() }),
    onSuccess: useShowSaved(),
    // The Guild may be gone. Not awaited: the message must not wait for the list.
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
}

export function useRemoveGuild(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(deleteGuild(guildId)),
    onSuccess: async () => {
      // As above: a late list must not bring the card back.
      await queryClient.cancelQueries({ queryKey: guildKeys.list() });
      queryClient.setQueryData(guildKeys.list(), (guilds) => guilds?.filter((other) => other.id !== guildId));
      // Entries shown in it have lost it.
      void queryClient.invalidateQueries({ queryKey: discordContentKeys.all });
    },
    // Refused: the bot may be back in the Guild.
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
}

export function useEndSilence(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(endSilence(guildId)),
    onSuccess: async () => {
      // As above: a late list must not bring the silence back.
      await queryClient.cancelQueries({ queryKey: guildKeys.list() });
      queryClient.setQueryData(guildKeys.list(), (guilds) =>
        guilds?.map((other) => (other.id === guildId ? { ...other, silenced_until: null } : other)),
      );
    },
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
}

export function useResetNextSong(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(resetNextSong(guildId)),
    onMutate: () => queryClient.cancelQueries({ queryKey: guildKeys.list() }),
    onSuccess: useShowSaved(),
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
}
