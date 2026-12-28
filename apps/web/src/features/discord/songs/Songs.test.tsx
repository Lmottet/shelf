import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCreateSongUrl,
  getDeleteSongUrl,
  getListGuildChannelsUrl,
  getListGuildsUrl,
  getListSongsUrl,
  getReplaceSongUrl,
  type Guild,
  type Language,
  type Song,
  type SongInput,
} from '@shelf/contract';
import { NNBSP } from '@shelf/shared';

import { aHold, aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

function aGuild(id: string, name: string, left_at: string | null = null): Guild {
  return {
    id,
    discord_id: '100000000000000001',
    name,
    commands_enabled: true,
    reactions_enabled: false,
    birthdays_enabled: false,
    songs_enabled: false,
    book_club_enabled: false,
    post_channel_id: null,
    left_at,
    silenced_until: null,
    next_song_at: null,
  };
}

const book = aGuild('guild-book', 'Book Club');
const atlas = aGuild('guild-atlas', 'Atlas', '2026-12-01T10:00:00Z');

function aSong(overrides: Partial<Song> = {}): Song {
  return { id: 'song-apple', name: 'Apple waltz', body: 'Round the core', all_guilds: true, guild_ids: [], ...overrides };
}

const pear = aSong({ id: 'song-pear', name: 'Pear polka', body: 'Été sec', all_guilds: false, guild_ids: [book.id, atlas.id] });
const fig = aSong({ id: 'song-fig', name: 'Fig fugue', body: 'Seeds', all_guilds: false });

function channelsHandler(guild: Guild) {
  return http.get(apiUrl(getListGuildChannelsUrl(guild.id)), () => HttpResponse.json([]));
}

interface Written {
  songs: Song[];
  sent: SongInput[];
  deleted: string[];
}

/** Replacing and deleting one Song, as the API does. */
function songHandlers(state: Written, id: string) {
  const replace = async ({ request }: { request: Request }) => {
    const input = (await request.json()) as SongInput;
    state.sent.push(input);
    const saved = { id, ...input };
    state.songs = state.songs.map((other) => (other.id === id ? saved : other));
    return HttpResponse.json(saved);
  };
  const remove = () => {
    state.deleted.push(id);
    state.songs = state.songs.filter((other) => other.id !== id);
    return new HttpResponse(null, { status: 204 });
  };
  const putUrl = apiUrl(getReplaceSongUrl(id));
  const goneUrl = apiUrl(getDeleteSongUrl(id));
  return [http.put(putUrl, replace), http.delete(goneUrl, remove)];
}

/** The API holding these Songs, recording what is written to it. */
function api(songs: Song[], language: Language = 'en') {
  const state: Written = { songs, sent: [], deleted: [] };
  const create = async ({ request }: { request: Request }) => {
    const input = (await request.json()) as SongInput;
    state.sent.push(input);
    const song = { id: 'song-new', ...input };
    state.songs = [...state.songs, song];
    return HttpResponse.json(song, { status: 201 });
  };
  const guildsUrl = apiUrl(getListGuildsUrl());
  const listUrl = apiUrl(getListSongsUrl());
  const postUrl = apiUrl(getCreateSongUrl());
  server.use(
    meHandler(aMe({ role: 'admin', language })),
    http.get(guildsUrl, () => HttpResponse.json([book, atlas])),
    // The Guild cards, where the Discord section opens.
    channelsHandler(book),
    channelsHandler(atlas),
    http.get(listUrl, () => HttpResponse.json(state.songs)),
    http.post(postUrl, create),
    ...songs.flatMap((song) => songHandlers(state, song.id)),
  );
  return state;
}

async function line(name: string) {
  const link = await screen.findByRole('link', { name });
  return within(link.closest('li') as HTMLElement);
}

describe('the list of Songs', () => {
  it('is reached from the Discord section and says where each Song shows', async () => {
    api([aSong(), fig, pear]);
    const { router, user } = renderApp('/admin/discord', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Songs' }));

    const apple = await line('Apple waltz');
    expect(apple.getByText('All guilds')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/songs');
    const polka = await line('Pear polka');
    expect(polka.getByText('Book Club and Atlas (left)')).toBeInTheDocument();
    const fugue = await line('Fig fugue');
    expect(fugue.getByText('Shows nowhere')).toBeInTheDocument();
  });

  it('is filtered by name or text as you type, the filter kept in the address', async () => {
    api([aSong(), pear]);
    const { router, user } = renderApp('/admin/discord/songs', { languages: ['en'] });

    await user.type(await screen.findByRole('searchbox', { name: 'Filter' }), 'ete');

    await waitFor(() => {
      expect(screen.queryByRole('link', { name: 'Apple waltz' })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('link', { name: 'Pear polka' })).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ q: 'ete' });

    await user.type(screen.getByRole('searchbox'), 'zzz');
    expect(await screen.findByText('Nothing matches.')).toBeInTheDocument();
  });

  it('keeps the cursor where you type in the filter', async () => {
    api([aSong(), pear]);
    const { user } = renderApp('/admin/discord/songs?q=ae', { languages: ['en'] });

    await user.type(await screen.findByRole('searchbox', { name: 'Filter' }), 'xy', { initialSelectionStart: 1, initialSelectionEnd: 1 });

    expect(screen.getByRole('searchbox', { name: 'Filter' })).toHaveValue('axye');
  });

  it('starts filtered from the address', async () => {
    api([aSong(), pear]);
    renderApp('/admin/discord/songs?q=ete', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Pear polka' })).toBeInTheDocument();
    expect(screen.getByRole('searchbox', { name: 'Filter' })).toHaveValue('ete');
    expect(screen.queryByRole('link', { name: 'Apple waltz' })).not.toBeInTheDocument();
  });

  it('says in French that there is nothing', async () => {
    api([], 'fr');
    renderApp('/admin/discord/songs');

    expect(await screen.findByText('Aucune chanson pour le moment.')).toBeInTheDocument();
  });
});

describe('writing a Song', () => {
  it('creates one shown in chosen Guilds, then goes back to the list', async () => {
    const state = api([]);
    const { router, user } = renderApp('/admin/discord/songs', { languages: ['en'] });
    await user.click(await screen.findByRole('link', { name: 'New song' }));

    await user.type(await screen.findByRole('textbox', { name: 'Name' }), 'Plum tango');
    await user.type(screen.getByRole('textbox', { name: 'Text' }), 'Stone fruit');
    await user.click(screen.getByRole('radio', { name: 'Only these' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Choose at least one guild.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);

    await user.click(screen.getByRole('checkbox', { name: /Book Club/ }));
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('link', { name: 'Plum tango' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/songs');
    expect(state.sent).toEqual([{ name: 'Plum tango', body: 'Stone fruit', all_guilds: false, guild_ids: [book.id] }]);
  });

  it('never widens a Song that shows nowhere', async () => {
    const state = api([fig]);
    const { user } = renderApp(`/admin/discord/songs/${fig.id}`, { languages: ['en'] });

    expect(await screen.findByRole('radio', { name: 'Only these' })).toBeChecked();
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('Choose at least one guild.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);
  });

  it('counts an emoji as one character', async () => {
    const state = api([]);
    const { user } = renderApp('/admin/discord/songs/new', { languages: ['en'] });

    // Pasted: typing 50 characters takes seconds.
    await user.click(await screen.findByRole('textbox', { name: 'Name' }));
    await user.paste('🎵'.repeat(50));
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('Enter a text.')).toBeInTheDocument();
    expect(screen.queryByText(/50 characters/)).not.toBeInTheDocument();
    await user.type(screen.getByRole('textbox', { name: 'Name' }), 'a');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('The name must be 50 characters or fewer.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);
  });

  it('says under the name that it is taken, keeping what was typed', async () => {
    api([]);
    const taken = aProblem(409, 'conflict');
    const url = apiUrl(getCreateSongUrl());
    server.use(http.post(url, () => problemResponse(taken)));
    const { user } = renderApp('/admin/discord/songs/new', { languages: ['en'] });

    await user.type(await screen.findByRole('textbox', { name: 'Name' }), 'Apple waltz');
    await user.type(screen.getByRole('textbox', { name: 'Text' }), 'Core');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('A song already has this name.')).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Text' })).toHaveValue('Core');
  });

  it('drops the refusal of a name once it is changed', async () => {
    const state = api([]);
    const taken = aProblem(409, 'conflict');
    const url = apiUrl(getCreateSongUrl());
    server.use(http.post(url, () => problemResponse(taken), { once: true }));
    const { router, user } = renderApp('/admin/discord/songs/new', { languages: ['en'] });
    await user.type(await screen.findByRole('textbox', { name: 'Name' }), 'Apple');
    await user.type(screen.getByRole('textbox', { name: 'Text' }), 'Core');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('A song already has this name.')).toBeInTheDocument();

    await user.type(screen.getByRole('textbox', { name: 'Name' }), ' 2');
    await user.type(screen.getByRole('textbox', { name: 'Text' }), '!');
    expect(screen.queryByText('A song already has this name.')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/discord/songs');
    });
    expect(state.sent).toEqual([{ name: 'Apple 2', body: 'Core!', all_guilds: true, guild_ids: [] }]);
  });

  it('offers to try again when the Songs could not be read', async () => {
    api([aSong()]);
    const refusal = aProblem(403, 'forbidden');
    const url = apiUrl(getListSongsUrl());
    server.use(http.get(url, () => problemResponse(refusal), { once: true }));
    const { user } = renderApp('/admin/discord/songs/song-apple', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('textbox', { name: 'Name' })).toHaveValue('Apple waltz');
  });

  it('asks before leaving with unsaved changes', async () => {
    api([aSong()]);
    const { router, user } = renderApp('/admin/discord/songs/song-apple', { languages: ['en'] });
    await user.type(await screen.findByRole('textbox', { name: 'Text' }), '!');

    await user.click(screen.getByRole('link', { name: 'Songs' }));
    const dialog = await screen.findByRole('alertdialog', { name: 'Leave without saving?' });
    await user.click(within(dialog).getByRole('button', { name: 'Stay' }));
    expect(screen.getByRole('textbox', { name: 'Text' })).toHaveValue('Round the core!');

    await user.click(screen.getByRole('link', { name: 'Songs' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Leave' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/discord/songs');
    });
  });

  it('saves a change without asking', async () => {
    const state = api([aSong()]);
    const { router, user } = renderApp('/admin/discord/songs/song-apple', { languages: ['en'] });

    await user.type(await screen.findByRole('textbox', { name: 'Text' }), '!');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/discord/songs');
    });
    expect(state.sent).toEqual([{ name: 'Apple waltz', body: 'Round the core!', all_guilds: true, guild_ids: [] }]);
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });

  it('stays where you went when you leave while it is saving', async () => {
    api([aSong()]);
    const held = aHold();
    const url = apiUrl(getReplaceSongUrl('song-apple'));
    server.use(
      http.put(url, async () => {
        await held.released;
        return HttpResponse.json(aSong({ body: 'Round the core!' }));
      }),
    );
    const { router, user, queryClient } = renderApp('/admin/discord/songs/song-apple', { languages: ['en'] });
    await user.type(await screen.findByRole('textbox', { name: 'Text' }), '!');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    await user.click(screen.getByRole('link', { name: 'Guilds' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Leave' }));
    await screen.findByRole('list', { name: 'Guilds' });
    held.release();
    await waitFor(() => {
      expect(queryClient.isMutating()).toBe(0);
    });

    expect(router.state.location.pathname).toBe('/admin/discord');
  });

  it('says why a deletion failed after a save had failed', async () => {
    api([aSong()]);
    const url = apiUrl(getReplaceSongUrl('song-apple'));
    const goneUrl = apiUrl(getDeleteSongUrl('song-apple'));
    server.use(
      http.put(url, () => problemResponse(aProblem(500, 'internal'))),
      http.delete(goneUrl, () => problemResponse(aProblem(403, 'forbidden'))),
    );
    const { user } = renderApp('/admin/discord/songs/song-apple', { languages: ['en'] });
    await user.click(await screen.findByRole('button', { name: 'Save' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Something went wrong on the server.');

    await user.click(screen.getByRole('button', { name: 'Delete' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Delete for good' }));

    await waitFor(() => {
      expect(screen.getByRole('alert')).toHaveTextContent('You don’t have access to this.');
    });
  });

  it('confirms a deletion, naming the Song', async () => {
    const state = api([aSong(), pear]);
    const { user } = renderApp('/admin/discord/songs/song-apple', { languages: ['fr-FR'] });
    server.use(meHandler(aMe({ role: 'admin', language: 'fr' })));

    await user.click(await screen.findByRole('button', { name: 'Supprimer' }));
    const dialog = await screen.findByRole('alertdialog', { name: `Supprimer Apple waltz${NNBSP}?` });
    await user.click(within(dialog).getByRole('button', { name: 'Supprimer pour de bon' }));

    expect(await screen.findByRole('link', { name: 'Pear polka' })).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByRole('link', { name: 'Apple waltz' })).not.toBeInTheDocument();
    });
    expect(state.deleted).toEqual(['song-apple']);
  });

  it('shows the not-found page for a Song that is gone', async () => {
    api([aSong()]);
    renderApp('/admin/discord/songs/song-gone', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Back to home' })).toBeInTheDocument();
  });
});
