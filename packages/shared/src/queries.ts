import type { DataTag, QueryFunctionContext, QueryObserverOptions } from '@tanstack/query-core';

import type {
  AdminBlogPost,
  AdminBlogPostSummary,
  AuthorPage,
  Birthday,
  CommandReplyList,
  DiscordLink,
  Edition,
  Guild,
  GuildChannel,
  LibraryStats,
  LibraryView,
  LookupResult,
  Me,
  Meeting,
  MeetingSummary,
  OwnLibraryItem,
  RandomReply,
  SeriesPage,
  SessionInfo,
  Song,
  Trigger,
} from '@shelf/contract/model';

import type { ApiError } from './api-error';

// Plain option objects typed with query-core: react-query's `queryOptions()` is an identity
// function, so apps can pass these to `useQuery` as they are, or wrap them to add options.

type MeDetailKey = DataTag<readonly ['me', 'detail'], Me, ApiError>;

/** Cache keys for the signed-in User. Clear the whole cache on sign-out. */
export const meKeys = {
  /** Prefix of every query about the signed-in User. */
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

type SessionListKey = DataTag<readonly ['me', 'sessions'], SessionInfo[], ApiError>;

/** Cache keys for the signed-in User's Sessions. */
export const sessionKeys = {
  /** Every live Session of theirs (`GET /me/sessions`). */
  list: () => [...meKeys.all, 'sessions'] as const as SessionListKey,
};

/** Query options for the Session list. `fetchSessions` is the app's configured call, as for {@link meQueryOptions}. */
export function sessionsQueryOptions(fetchSessions: (signal: AbortSignal) => Promise<SessionInfo[]>) {
  return {
    queryKey: sessionKeys.list(),
    queryFn: ({ signal }: QueryFunctionContext<SessionListKey>) => fetchSessions(signal),
  } satisfies QueryObserverOptions<SessionInfo[], ApiError, SessionInfo[], SessionInfo[], SessionListKey>;
}

type GuildListKey = DataTag<readonly ['guilds', 'list'], Guild[], ApiError>;

/** Cache keys for Discord Guilds (Admins). */
export const guildKeys = {
  /** Prefix of every query about Guilds. */
  all: ['guilds'] as const,
  /** Every Guild (`GET /discord/guilds`). */
  list: () => [...guildKeys.all, 'list'] as const as GuildListKey,
  /** The channels of one Guild the bot can post in (`GET /discord/guilds/{id}/channels`). */
  channels: (guildId: string) => [...guildKeys.all, 'channels', guildId] as const as GuildChannelsKey,
};

type GuildChannelsKey = DataTag<readonly ['guilds', 'channels', string], GuildChannel[], ApiError>;

/** Query options for one Guild's channels. `fetchChannels` is the app's configured call, as for {@link meQueryOptions}. */
export function guildChannelsQueryOptions(guildId: string, fetchChannels: (signal: AbortSignal) => Promise<GuildChannel[]>) {
  return {
    queryKey: guildKeys.channels(guildId),
    queryFn: ({ signal }: QueryFunctionContext<GuildChannelsKey>) => fetchChannels(signal),
  } satisfies QueryObserverOptions<GuildChannel[], ApiError, GuildChannel[], GuildChannel[], GuildChannelsKey>;
}

/** Query options for the Guild list. `fetchGuilds` is the app's configured call, as for {@link meQueryOptions}. */
export function guildsQueryOptions(fetchGuilds: (signal: AbortSignal) => Promise<Guild[]>) {
  return {
    queryKey: guildKeys.list(),
    queryFn: ({ signal }: QueryFunctionContext<GuildListKey>) => fetchGuilds(signal),
  } satisfies QueryObserverOptions<Guild[], ApiError, Guild[], Guild[], GuildListKey>;
}

type OwnDiscordLinkKey = DataTag<readonly ['discord-link', 'own'], DiscordLink | null, ApiError>;

/** Cache keys for Discord links. */
export const discordLinkKeys = {
  /** The signed-in User's own link (`GET /me/discord-link`), `null` when there is none. */
  own: () => ['discord-link', 'own'] as const as OwnDiscordLinkKey,
  /** What a Link request would link (`POST /discord/link-requests/preview`). */
  request: (token: string) => ['discord-link', 'request', token] as const,
};

/** Query options for the User's own Discord link. `fetchLink` answers `null` for none, otherwise as for {@link meQueryOptions}. */
export function ownDiscordLinkQueryOptions(fetchLink: (signal: AbortSignal) => Promise<DiscordLink | null>) {
  return {
    queryKey: discordLinkKeys.own(),
    queryFn: ({ signal }: QueryFunctionContext<OwnDiscordLinkKey>) => fetchLink(signal),
  } satisfies QueryObserverOptions<DiscordLink | null, ApiError, DiscordLink | null, DiscordLink | null, OwnDiscordLinkKey>;
}
/** Cache keys for what Admins write for the Discord bot, one list per kind. */
export const discordContentKeys = {
  /** Prefix of every list. */
  all: ['discord-content'] as const,
};

/**
 * What the API answers for one kind of content: its key and its query options. `fetchList` is the app's
 * configured call, as for {@link meQueryOptions}.
 */
function contentAnswer<List>(kind: string) {
  type Key = DataTag<readonly ['discord-content', string], List, ApiError>;
  const key = () => [...discordContentKeys.all, kind] as const as Key;
  return {
    key,
    options(fetchList: (signal: AbortSignal) => Promise<List>) {
      return {
        queryKey: key(),
        queryFn: ({ signal }: QueryFunctionContext<Key>) => fetchList(signal),
      } satisfies QueryObserverOptions<List, ApiError, List, List, Key>;
    },
  };
}

/** A kind whose answer is its entries. */
function contentList<Entry>(kind: string) {
  return contentAnswer<Entry[]>(kind);
}

/** Every Song (`GET /discord/songs`). */
export const songList = contentList<Song>('songs');

/** Every Trigger (`GET /discord/triggers`). */
export const triggerList = contentList<Trigger>('triggers');

/** Every Random reply (`GET /discord/random-replies`). */
export const randomReplyList = contentList<RandomReply>('random-replies');

/** Every Command reply and the commands that can have them (`GET /discord/command-replies`). */
export const commandReplyList = contentAnswer<CommandReplyList>('command-replies');

/** Every Birthday (`GET /discord/birthdays`). */
export const birthdayList = contentList<Birthday>('birthdays');

type OwnItemsKey = DataTag<readonly ['library', 'own-items'], OwnLibraryItem[], ApiError>;

/** Cache keys for the signed-in User's Library. */
export const libraryKeys = {
  /** Prefix of every query about your Library. */
  all: ['library'] as const,
  /** Every item of your Library, Wishlist included, oldest first (`GET /me/library/items`). */
  ownItems: () => [...libraryKeys.all, 'own-items'] as const as OwnItemsKey,
  /** Your reading figures and goal for a year, or all time for `null` (`GET /me/library/stats`). */
  stats: (year: number | null) =>
    [...libraryKeys.all, 'stats', year] as const as DataTag<readonly ['library', 'stats', number | null], LibraryStats, ApiError>,
  /** The books you finished in a year, or ever for `null` (`GET /me/library/finished-readings`). */
  finished: (year: number | null) => [...libraryKeys.all, 'finished', year] as const,
  /** Your Streak and Badges (`GET /me/library/badges`). */
  badges: () => [...libraryKeys.all, 'badges'] as const,
  /** The Readings of one of your items (`GET /me/library/items/{id}/readings`). */
  readings: (itemId: string) => [...libraryKeys.all, 'readings', itemId] as const,
  /** The progress of one Reading (`GET .../readings/{reading_id}/progress`). */
  progress: (itemId: string, readingId: string) => [...libraryKeys.all, 'progress', itemId, readingId] as const,
  /** Your running timer (`GET /me/sittings/running`). */
  runningSitting: () => [...libraryKeys.all, 'running-sitting'] as const,
  /** The Sittings of one Reading (`GET .../readings/{reading_id}/sittings`). */
  sittings: (itemId: string, readingId: string) => [...libraryKeys.all, 'sittings', itemId, readingId] as const,
  /** Every Quote of yours (`GET /me/library/quotes`). */
  ownQuotes: () => [...libraryKeys.all, 'own-quotes'] as const,
  /** The Quotes of one of your items (`GET /me/library/items/{id}/quotes`). */
  quotes: (itemId: string) => [...libraryKeys.all, 'quotes', itemId] as const,
  /** The Loans of one of your items (`GET /me/library/items/{id}/loans`). */
  loans: (itemId: string) => [...libraryKeys.all, 'loans', itemId] as const,
};

/** Cache keys for what another member's Library shows (`GET /libraries/{id}/...`). */
export const memberLibraryKeys = {
  all: ['member-library'] as const,
  view: (libraryId: string) => [...memberLibraryKeys.all, libraryId] as const as DataTag<readonly ['member-library', string], LibraryView, ApiError>,
  /** Every member's Library (`GET /libraries`). */
  list: () => [...memberLibraryKeys.all, 'list'] as const,
  /** What the others are reading (`GET /libraries/reading`). */
  readingNow: () => [...memberLibraryKeys.all, 'reading-now'] as const,
  /** A member's figures for a year, or all time for `null` (`GET /libraries/{id}/stats`). */
  stats: (libraryId: string, year: number | null) => [...memberLibraryKeys.view(libraryId), 'stats', year] as const,
  /** The books a member finished in a year, or ever for `null` (`GET /libraries/{id}/finished-readings`). */
  finished: (libraryId: string, year: number | null) => [...memberLibraryKeys.view(libraryId), 'finished', year] as const,
  /** A member's Streak and Badges (`GET /libraries/{id}/badges`). */
  badges: (libraryId: string) => [...memberLibraryKeys.view(libraryId), 'badges'] as const,
  quotes: (libraryId: string, itemId: string) => [...memberLibraryKeys.view(libraryId), itemId, 'quotes'] as const,
  loans: (libraryId: string, itemId: string) => [...memberLibraryKeys.view(libraryId), itemId, 'loans'] as const,
};

/** Cache keys for Tags. */
export const tagKeys = {
  /** Every Tag (`GET /tags`). */
  list: () => ['tags', 'list'] as const,
  /** Your own suggestions (`GET /me/tag-suggestions`). */
  ownSuggestions: () => ['tags', 'own-suggestions'] as const,
  /** Every member's pending suggestions (`GET /tag-suggestions`, Admins). */
  pendingSuggestions: () => ['tags', 'pending-suggestions'] as const,
};

/** Cache keys for Series. */
export const seriesKeys = {
  /** Prefix of every query about Series. */
  all: ['series'] as const,
  /** One Series with its books (`GET /series/{id}`). */
  detail: (id: string) => [...seriesKeys.all, 'detail', id] as const as DataTag<readonly ['series', 'detail', string], SeriesPage, ApiError>,
  /** The Series whose name holds a text (`GET /series?q=`). */
  searches: () => ['series', 'search'] as const,
  /** Those whose names read alike (`GET /series/lookalikes`). */
  lookalikes: () => ['series', 'lookalikes'] as const,
  search: (text: string) => [...seriesKeys.searches(), text] as const,
};

/** Cache keys for members. */
export const userKeys = {
  /** Every member by name (`GET /users/names`). */
  names: () => ['users', 'names'] as const,
  /** Every User with their email (`GET /users`, Admins). */
  all: () => ['users', 'all'] as const,
};

/** Cache keys for Invitations. */
export const invitationKeys = {
  /** Every Invitation, newest first (`GET /invitations`, Admins). */
  all: () => ['invitations'] as const,
};

/** Cache keys for the shared Editions. */
export const editionKeys = {
  /** Prefix of every query about Editions. */
  all: ['editions'] as const,
  /** One Edition (`GET /editions/{id}`). */
  detail: (id: string) => [...editionKeys.all, 'detail', id] as const as DataTag<readonly ['editions', 'detail', string], Edition, ApiError>,
  /** What a lookup of this ISBN-13 answered (`POST /editions/lookup`). */
  lookup: (isbn: string) => [...editionKeys.all, 'lookup', isbn] as const as DataTag<readonly ['editions', 'lookup', string], LookupResult, ApiError>,
  /** The Editions a text finds (`GET /editions?q=`). */
  search: (text: string) => [...editionKeys.all, 'search', text] as const,
  /** The owned Editions a text finds, with their owners (`GET /editions/owned?q=`). */
  owned: (text: string) => [...editionKeys.all, 'owned', text] as const,
  /** Who holds an Edition (`GET /editions/{id}/holders`). */
  holders: (id: string) => [...editionKeys.all, 'holders', id] as const,
};

/** Cache keys for Authors. */
export const authorKeys = {
  /** One Author with their books (`GET /authors/{id}`). */
  detail: (id: string) => ['authors', 'detail', id] as const as DataTag<readonly ['authors', 'detail', string], AuthorPage, ApiError>,
  /** The Authors whose name holds a text (`GET /authors?q=`). */
  searches: () => ['authors', 'search'] as const,
  /** Those whose names read alike (`GET /authors/lookalikes`). */
  lookalikes: () => ['authors', 'lookalikes'] as const,
  search: (text: string) => [...authorKeys.searches(), text] as const,
};

/** Cache keys for Loans. */
export const loanKeys = {
  /** Prefix of every list of Loans. */
  all: ['loans'] as const,
  /** The Loans on your books (`GET /me/loans`). */
  own: () => [...loanKeys.all, 'own'] as const,
  /** The Loans naming you as borrower (`GET /me/loans/borrowed`). */
  borrowed: () => [...loanKeys.all, 'borrowed'] as const,
};

type MeetingListKey = DataTag<readonly ['meetings', 'list'], MeetingSummary[], ApiError>;
type MeetingDetailKey = DataTag<readonly ['meetings', 'detail', string], Meeting, ApiError>;

/** Cache keys for Book clubs. */
export const clubKeys = {
  /** Your Book clubs (`GET /book-clubs`). */
  list: () => ['clubs', 'list'] as const,
  /** One Book club (`GET /book-clubs/{id}`). */
  detail: (id: string) => ['clubs', 'detail', id] as const,
  /** Whom to invite (`GET /book-clubs/{id}/invitable`). */
  invitable: (id: string) => ['clubs', 'invitable', id] as const,
  /** Those inviting you (`GET /me/club-invitations`). */
  invitations: () => ['clubs', 'invitations'] as const,
  /** Every Book club (`GET /admin/book-clubs`, Admins). */
  admin: () => ['clubs', 'admin'] as const,
};

/** Cache keys for Meetings. */
export const meetingKeys = {
  /** Prefix of every query about Meetings. */
  all: ['meetings'] as const,
  /** Every Meeting (`GET /meetings`): the upcoming ones soonest first, then the past ones. */
  list: () => [...meetingKeys.all, 'list'] as const as MeetingListKey,
  /** One Meeting with who answered (`GET /meetings/{id}`). */
  detail: (id: string) => [...meetingKeys.all, 'detail', id] as const as MeetingDetailKey,
};

/** Query options for your Library Items. `fetchItems` is the app's configured call, as for {@link meQueryOptions}. */
export function ownItemsQueryOptions(fetchItems: (signal: AbortSignal) => Promise<OwnLibraryItem[]>) {
  return {
    queryKey: libraryKeys.ownItems(),
    queryFn: ({ signal }: QueryFunctionContext<OwnItemsKey>) => fetchItems(signal),
  } satisfies QueryObserverOptions<OwnLibraryItem[], ApiError, OwnLibraryItem[], OwnLibraryItem[], OwnItemsKey>;
}

// The one read a detail page's main spinner waits on, which a route also starts ahead of the page.
// Each `fetch…` is the app's configured call, as for {@link meQueryOptions}.

export function editionQueryOptions(id: string, fetchEdition: (signal: AbortSignal) => Promise<Edition>) {
  return {
    queryKey: editionKeys.detail(id),
    queryFn: ({ signal }: QueryFunctionContext<ReturnType<typeof editionKeys.detail>>) => fetchEdition(signal),
  } satisfies QueryObserverOptions<Edition, ApiError, Edition, Edition, ReturnType<typeof editionKeys.detail>>;
}

export function authorQueryOptions(id: string, fetchAuthor: (signal: AbortSignal) => Promise<AuthorPage>) {
  return {
    queryKey: authorKeys.detail(id),
    queryFn: ({ signal }: QueryFunctionContext<ReturnType<typeof authorKeys.detail>>) => fetchAuthor(signal),
  } satisfies QueryObserverOptions<AuthorPage, ApiError, AuthorPage, AuthorPage, ReturnType<typeof authorKeys.detail>>;
}

export function seriesQueryOptions(id: string, fetchSeries: (signal: AbortSignal) => Promise<SeriesPage>) {
  return {
    queryKey: seriesKeys.detail(id),
    queryFn: ({ signal }: QueryFunctionContext<ReturnType<typeof seriesKeys.detail>>) => fetchSeries(signal),
  } satisfies QueryObserverOptions<SeriesPage, ApiError, SeriesPage, SeriesPage, ReturnType<typeof seriesKeys.detail>>;
}

export function meetingQueryOptions(id: string, fetchMeeting: (signal: AbortSignal) => Promise<Meeting>) {
  return {
    queryKey: meetingKeys.detail(id),
    queryFn: ({ signal }: QueryFunctionContext<MeetingDetailKey>) => fetchMeeting(signal),
  } satisfies QueryObserverOptions<Meeting, ApiError, Meeting, Meeting, MeetingDetailKey>;
}

export function memberLibraryQueryOptions(libraryId: string, fetchLibrary: (signal: AbortSignal) => Promise<LibraryView>) {
  return {
    queryKey: memberLibraryKeys.view(libraryId),
    queryFn: ({ signal }: QueryFunctionContext<ReturnType<typeof memberLibraryKeys.view>>) => fetchLibrary(signal),
  } satisfies QueryObserverOptions<LibraryView, ApiError, LibraryView, LibraryView, ReturnType<typeof memberLibraryKeys.view>>;
}

export const adminPostKeys = {
  list: () => ['blog-posts', 'list'] as const as DataTag<readonly ['blog-posts', 'list'], AdminBlogPostSummary[], ApiError>,
  detail: (id: string) => ['blog-posts', 'detail', id] as const as DataTag<readonly ['blog-posts', 'detail', string], AdminBlogPost, ApiError>,
};
