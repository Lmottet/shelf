import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCreateBirthdayUrl,
  getDeleteBirthdayUrl,
  getListBirthdaysUrl,
  getListGuildChannelsUrl,
  getListGuildsUrl,
  getReplaceBirthdayUrl,
  type Birthday,
  type BirthdayInput,
  type Guild,
  type Language,
} from '@shelf/contract';

import { aMe, apiUrl, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const book: Guild = {
  id: 'guild-book',
  discord_id: '100000000000000001',
  name: 'Book Club',
  commands_enabled: true,
  reactions_enabled: false,
  birthdays_enabled: true,
  songs_enabled: false,
  book_club_enabled: false,
  post_channel_id: null,
  left_at: null,
  silenced_until: null,
  next_song_at: null,
};

function aBirthday(overrides: Partial<Birthday> = {}): Birthday {
  return { id: 'birthday-plum', name: 'Plum', month: 2, day: 29, body: 'Cake!', guild_ids: [book.id], ...overrides };
}

const fig = aBirthday({ id: 'birthday-fig', name: 'Fig', month: 3, day: 10, body: 'Seeds', guild_ids: [] });

interface Written {
  birthdays: Birthday[];
  sent: BirthdayInput[];
  deleted: string[];
}

type Resolver = (info: { request: Request }) => Promise<Response>;

/** Replacing and deleting one Birthday, as the API does. */
function birthdayHandlers(state: Written, id: string, replace: Resolver) {
  const remove = () => {
    state.deleted.push(id);
    state.birthdays = state.birthdays.filter((other) => other.id !== id);
    return new HttpResponse(null, { status: 204 });
  };
  const putUrl = apiUrl(getReplaceBirthdayUrl(id));
  const goneUrl = apiUrl(getDeleteBirthdayUrl(id));
  return [http.put(putUrl, replace), http.delete(goneUrl, remove)];
}

/** The API holding these Birthdays, recording what is written to it. */
function api(birthdays: Birthday[], language: Language = 'en') {
  const state: Written = { birthdays, sent: [], deleted: [] };
  const write =
    (id: string, status: number) =>
    async ({ request }: { request: Request }) => {
      const input = (await request.json()) as BirthdayInput;
      state.sent.push(input);
      const saved = { id, ...input };
      state.birthdays = [...state.birthdays.filter((other) => other.id !== id), saved];
      return HttpResponse.json(saved, { status });
    };
  const guildsUrl = apiUrl(getListGuildsUrl());
  const channelsUrl = apiUrl(getListGuildChannelsUrl(book.id));
  const listUrl = apiUrl(getListBirthdaysUrl());
  const postUrl = apiUrl(getCreateBirthdayUrl());
  const create = write('birthday-new', 201);
  server.use(
    meHandler(aMe({ role: 'admin', language })),
    http.get(guildsUrl, () => HttpResponse.json([book])),
    // The Guild cards, where the Discord section opens.
    http.get(channelsUrl, () => HttpResponse.json([])),
    http.get(listUrl, () => HttpResponse.json(state.birthdays)),
    http.post(postUrl, create),
    ...birthdays.flatMap(({ id }) => birthdayHandlers(state, id, write(id, 200))),
  );
  return state;
}

async function line(name: string) {
  const link = await screen.findByRole('link', { name });
  return within(link.closest('li') as HTMLElement);
}

describe('the list of Birthdays', () => {
  it('is reached from the Discord section and gives each date and Guild', async () => {
    api([aBirthday(), fig]);
    const { router, user } = renderApp('/admin/discord', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Birthdays' }));

    const plum = await line('Plum');
    expect(plum.getByText('February 29')).toBeInTheDocument();
    expect(await plum.findByText('Book Club')).toBeInTheDocument();
    const other = await line('Fig');
    expect(other.getByText('Shows nowhere')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/birthdays');
  });

  it('is filtered by name, message or date, in French', async () => {
    api([aBirthday(), fig], 'fr');
    const { user } = renderApp('/admin/discord/birthdays');

    await user.type(await screen.findByRole('searchbox', { name: 'Filtrer' }), 'fevrier');

    expect(await screen.findByRole('link', { name: 'Plum' })).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByRole('link', { name: 'Fig' })).not.toBeInTheDocument();
    });
  });
});

describe('writing a Birthday', () => {
  it('asks for a real date and a Guild, offering no "all Guilds"', async () => {
    const state = api([]);
    const { router, user } = renderApp('/admin/discord/birthdays/new', { languages: ['en'] });

    await user.type(await screen.findByRole('textbox', { name: 'Name' }), 'Plum');
    await user.type(screen.getByRole('textbox', { name: 'Message' }), 'Cake!');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Choose a day.')).toBeInTheDocument();
    expect(screen.getByText('Choose a month.')).toBeInTheDocument();
    expect(screen.getByText('Choose at least one guild.')).toBeInTheDocument();
    expect(screen.queryByRole('radio')).not.toBeInTheDocument();

    await user.selectOptions(screen.getByRole('combobox', { name: 'Day' }), '30');
    await user.selectOptions(screen.getByRole('combobox', { name: 'Month' }), 'February');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('This month has no such day.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);

    await user.selectOptions(screen.getByRole('combobox', { name: 'Day' }), '29');
    await user.click(screen.getByRole('checkbox', { name: 'Book Club' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('link', { name: 'Plum' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/birthdays');
    expect(state.sent).toEqual([{ name: 'Plum', month: 2, day: 29, body: 'Cake!', guild_ids: [book.id] }]);
  });

  it('saves a change to one', async () => {
    const state = api([aBirthday()]);
    const { user } = renderApp('/admin/discord/birthdays/birthday-plum', { languages: ['en'] });

    await user.selectOptions(await screen.findByRole('combobox', { name: 'Month' }), 'March');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('March 29')).toBeInTheDocument();
    expect(state.sent).toEqual([{ name: 'Plum', month: 3, day: 29, body: 'Cake!', guild_ids: [book.id] }]);
  });

  it('confirms a deletion, naming whose it is', async () => {
    const state = api([aBirthday(), fig]);
    const { user } = renderApp('/admin/discord/birthdays/birthday-plum', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Delete' }));
    const dialog = await screen.findByRole('alertdialog', { name: 'Delete Plum’s birthday?' });
    await user.click(within(dialog).getByRole('button', { name: 'Delete for good' }));

    expect(await screen.findByRole('link', { name: 'Fig' })).toBeInTheDocument();
    expect(state.deleted).toEqual(['birthday-plum']);
  });

  it('shows the not-found page for one that is gone', async () => {
    api([aBirthday()]);
    renderApp('/admin/discord/birthdays/birthday-gone', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Back to home' })).toBeInTheDocument();
  });
});
