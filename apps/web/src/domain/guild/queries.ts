import { useMutation, useMutationState, useQuery, useQueryClient } from '@tanstack/react-query';

import { deleteGuild, endSilence, listGuildChannels, listGuilds, resetNextSong, updateGuild, type Guild, type UpdateGuild } from '@shelf/contract';
import { guildChannelsQueryOptions, guildKeys, guildsQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useGuilds() {
  return useQuery({ ...guildsQueryOptions((signal) => unwrap(listGuilds({ signal }))), meta: { shows: ['guild'] } });
}

/** The channels Discord says the bot can post in right now. */
export function useGuildChannels(guildId: string) {
  return useQuery({
    ...guildChannelsQueryOptions(guildId, (signal) => unwrap(listGuildChannels(guildId, { signal }))),
    // Each read asks Discord: no change does.
    meta: { shows: [] },
  });
}

function useShowSaved() {
  const queryClient = useQueryClient();
  return async (saved: Guild) => {
    // A refetch begun while saving could answer later, with the old settings.
    await queryClient.cancelQueries({ queryKey: guildKeys.list() });
    queryClient.setQueryData(guildKeys.list(), (guilds) => guilds?.map((other) => (other.id === saved.id ? saved : other)));
  };
}

/**
 * Every save of a Guild answers with the whole Guild: they run one at a time, in the order asked,
 * so that a late answer cannot undo a newer one.
 */
const inTurn = (guildId: string) => ({ id: `guild-${guildId}` });

const choiceKey = (guildId: string) => ['guild-choice', guildId];

/**
 * A Guild as chosen: what is not saved yet shows already, and a refused choice flips back by
 * itself.
 */
export function useChosenGuild(guild: Guild): Guild {
  const unsaved = useMutationState({
    filters: { mutationKey: choiceKey(guild.id), status: 'pending' },
    select: (mutation) => mutation.state.variables as UpdateGuild,
  });
  return unsaved.reduce<Guild>((chosen, choice) => ({ ...chosen, ...choice }) as Guild, guild);
}

export function useUpdateGuild(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['guild'] },
    mutationKey: choiceKey(guildId),
    scope: inTurn(guildId),
    mutationFn: (change: UpdateGuild) => unwrap(updateGuild(guildId, change)),
    onMutate: () => queryClient.cancelQueries({ queryKey: guildKeys.list() }),
    onSuccess: useShowSaved(),
  });
}

export function useRemoveGuild(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['guild', 'song', 'trigger', 'random-reply', 'command-reply', 'birthday'] },
    mutationFn: () => unwrap(deleteGuild(guildId)),
    onSuccess: async () => {
      // As above: a late list must not bring the card back.
      await queryClient.cancelQueries({ queryKey: guildKeys.list() });
      queryClient.setQueryData(guildKeys.list(), (guilds) => guilds?.filter((other) => other.id !== guildId));
    },
  });
}

export function useEndSilence(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['guild'] },
    scope: inTurn(guildId),
    mutationFn: () => unwrap(endSilence(guildId)),
    onSuccess: async () => {
      // As above: a late list must not bring the silence back.
      await queryClient.cancelQueries({ queryKey: guildKeys.list() });
      queryClient.setQueryData(guildKeys.list(), (guilds) =>
        guilds?.map((other) => (other.id === guildId ? { ...other, silenced_until: null } : other)),
      );
    },
  });
}

export function useResetNextSong(guildId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['guild'] },
    scope: inTurn(guildId),
    mutationFn: () => unwrap(resetNextSong(guildId)),
    onMutate: () => queryClient.cancelQueries({ queryKey: guildKeys.list() }),
    onSuccess: useShowSaved(),
  });
}
