import { useQuery } from '@tanstack/react-query';

import { listGuilds, type Guild } from '@shelf/contract';
import { guildsQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** Where an entry shows, as the API reads and writes it. */
export interface Scope {
  all_guilds: boolean;
  guild_ids: string[];
}

export function useGuilds() {
  return useQuery(guildsQueryOptions((signal) => unwrap(listGuilds({ signal }))));
}

/** A form's starting scope: the entry's own, all Guilds for a new one. */
export function scopeOf(entry: Scope | undefined): Scope {
  return { all_guilds: entry?.all_guilds ?? true, guild_ids: sortedIds(entry?.guild_ids ?? []) };
}

/** Ids in one order, so that the same choice reads as unchanged. */
export function sortedIds(ids: readonly string[]): string[] {
  return ids.toSorted((a, b) => a.localeCompare(b));
}

/** No Guild left to show in: its Guilds were deleted. */
export function isShownNowhere(scope: Scope): boolean {
  return !scope.all_guilds && scope.guild_ids.length === 0;
}

/**
 * The chosen scope as it is sent: a Guild deleted since it was chosen is left out. It never widens:
 * with none left, the form asks for one.
 */
export function sentScope(scope: Scope, guilds: readonly Guild[] | undefined): Scope {
  if (scope.all_guilds) return { all_guilds: true, guild_ids: [] };
  if (guilds === undefined) return scope;
  return { all_guilds: false, guild_ids: scope.guild_ids.filter((id) => guilds.some((guild) => guild.id === id)) };
}
