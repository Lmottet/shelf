import type { DataTag, QueryFunctionContext, QueryObserverOptions } from '@tanstack/query-core';

import type { Guild, Me } from '@shelf/contract/model';

import type { ApiError } from './api-error';

// Plain option objects typed with query-core: react-query's `queryOptions()` is an identity
// function, so apps can pass these to `useQuery` as they are, or wrap them to add options.

type MeDetailKey = DataTag<readonly ['me', 'detail'], Me, ApiError>;

/** Cache keys for the signed-in User. Clear the whole cache on sign-out. */
export const meKeys = {
  /** Prefix of every query about the signed-in User: invalidate it after `PATCH /me`. */
  all: ['me'] as const,
  /** The signed-in User (`GET /me`); `getQueryData` on it is typed as `Me`. */
  detail: () => [...meKeys.all, 'detail'] as const as MeDetailKey,
};

/**
 * Query options for the signed-in User. `fetchMe` is the app's configured call,
 * e.g. `(signal) => unwrap(getMe({ signal }))`; it receives the query's abort signal.
 */
export function meQueryOptions(fetchMe: (signal: AbortSignal) => Promise<Me>) {
  return {
    queryKey: meKeys.detail(),
    queryFn: ({ signal }: QueryFunctionContext<MeDetailKey>) => fetchMe(signal),
  } satisfies QueryObserverOptions<Me, ApiError, Me, Me, MeDetailKey>;
}

type GuildListKey = DataTag<readonly ['guilds', 'list'], Guild[], ApiError>;

/** Cache keys for Discord Guilds (Admins). */
export const guildKeys = {
  /** Prefix of every query about Guilds: invalidate it after changing one. */
  all: ['guilds'] as const,
  /** Every Guild (`GET /discord/guilds`). */
  list: () => [...guildKeys.all, 'list'] as const as GuildListKey,
};

/** Query options for the Guild list. `fetchGuilds` is the app's configured call, as for {@link meQueryOptions}. */
export function guildsQueryOptions(fetchGuilds: (signal: AbortSignal) => Promise<Guild[]>) {
  return {
    queryKey: guildKeys.list(),
    queryFn: ({ signal }: QueryFunctionContext<GuildListKey>) => fetchGuilds(signal),
  } satisfies QueryObserverOptions<Guild[], ApiError, Guild[], Guild[], GuildListKey>;
}
