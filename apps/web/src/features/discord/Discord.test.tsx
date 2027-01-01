import { act, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getDeleteGuildUrl,
  getEndSilenceUrl,
  getListAllBookClubsUrl,
  getListGuildChannelsUrl,
  getListGuildsUrl,
  getResetNextSongUrl,
  getUpdateGuildUrl,
  type Guild,
  type GuildChannel,
  type Language,
  type UpdateGuild,
} from '@shelf/contract';

import { aHold, aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

function aGuild(overrides: Partial<Guild> = {}): Guild {
  return {
    id: '01936f7e-0000-7000-8000-000000000101',
    discord_id: '100000000000000001',
    name: 'Book Club',
    commands_enabled: true,
    reactions_enabled: false,
    birthdays_enabled: false,
    songs_enabled: false,
    post_channel_id: null,
    left_at: null,
    silenced_until: null,
    next_song_at: null,
    ...overrides,
  };
}

function guildsHandler(guilds: Guild[]) {
  return http.get(apiUrl(getListGuildsUrl()), () => HttpResponse.json(guilds));
}

const admin = (language: Language = 'en') => meHandler(aMe({ role: 'admin', language }));

const channels: GuildChannel[] = [
  { discord_id: '11', name: 'general' },
  { discord_id: '12', name: 'music' },
];

function channelsHandler(guild: Guild) {
  return http.get(apiUrl(getListGuildChannelsUrl(guild.id)), () => HttpResponse.json(channels));
}

/** Saves like the API, so that the list answers the Guild as saved, and records each body it was sent. */
function updateHandler(guild: Guild, sent: UpdateGuild[]) {
  return http.patch(apiUrl(getUpdateGuildUrl(guild.id)), async ({ request }) => {
    const change = (await request.json()) as UpdateGuild;
    sent.push(change);
    Object.assign(guild, change);
    return HttpResponse.json(guild);
  });
}

async function card(name: string) {
  const heading = await screen.findByRole('heading', { name });
  return within(heading.closest('li') as HTMLElement);
}

describe('the Discord section of the Admin area', () => {
  it('is reached from Admin mode and lists the Guilds as the API orders them', async () => {
    server.use(admin(), guildsHandler([aGuild(), aGuild({ id: 'left', name: 'Atlas', left_at: '2026-12-01T10:00:00Z' })]), channelsHandler(aGuild()));
    const { router, user } = renderApp('/admin', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Discord' }));

    expect(await screen.findByRole('heading', { name: 'Discord' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord');
    const sections = screen.getByRole('navigation', { name: 'Discord sections' });
    expect(within(sections).getByRole('link', { name: 'Guilds' })).toHaveAttribute('aria-current', 'page');

    const list = await screen.findByRole('list', { name: 'Guilds' });
    const [present, left] = within(list).getAllByRole('listitem') as [HTMLElement, HTMLElement];
    expect(within(present).getByRole('heading', { name: 'Book Club' })).toBeInTheDocument();
    expect(within(present).queryByText('Left')).not.toBeInTheDocument();
    expect(within(left).getByRole('heading', { name: 'Atlas' })).toBeInTheDocument();
    expect(within(left).getByText('Left')).toBeInTheDocument();
  });

  it('says so in French when the bot is in no Guild', async () => {
    server.use(admin('fr'), guildsHandler([]));
    renderApp('/admin/discord');

    expect(await screen.findByText('Le bot n’est encore dans aucune guilde.')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Guildes' })).toBeInTheDocument();
  });

  it('says it is loading while the Guilds are read', async () => {
    const held = aHold();
    const list = http.get(apiUrl(getListGuildsUrl()), async () => {
      await held.released;
      return HttpResponse.json([]);
    });
    server.use(admin(), list);
    renderApp('/admin/discord', { languages: ['en'] });

    // The frame is there: what is loading is the list, not the route.
    await screen.findByRole('navigation', { name: 'Discord sections' });
    await waitFor(() => {
      expect(screen.getByRole('status')).toHaveTextContent('Loading');
    });
    held.release();
  });

  it('shows the not found page when what a page reads is not found', async () => {
    const list = http.get(apiUrl(getListGuildsUrl()), () => problemResponse(aProblem(404, 'not_found')));
    server.use(admin(), list);
    renderApp('/admin/discord', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Back to home' })).toBeVisible();
  });

  it('shows why the Guilds could not be read', async () => {
    const refusal = aProblem(403, 'forbidden');
    const refused = http.get(apiUrl(getListGuildsUrl()), () => problemResponse(refusal));
    server.use(admin(), refused);
    renderApp('/admin/discord', { languages: ['en'] });

    expect(await screen.findByRole('alert')).toBeInTheDocument();
  });

  it('offers to try again when the Guilds could not be read', async () => {
    const url = apiUrl(getListGuildsUrl());
    const refused = http.get(url, () => problemResponse(aProblem(403, 'forbidden')), { once: true });
    server.use(admin(), guildsHandler([aGuild()]), channelsHandler(aGuild()));
    server.use(refused);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('heading', { name: 'Book Club' })).toBeInTheDocument();
  });

  it('is not found by other Users', async () => {
    server.use(meHandler(aMe({ language: 'en', role: 'member' })));
    const { router } = renderApp('/admin/discord', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord');
  });
});

describe('the settings on a Guild card', () => {
  it('saves each switch on its own, at once', async () => {
    const sent: UpdateGuild[] = [];
    const shown = aGuild();
    server.use(admin(), guildsHandler([shown]), channelsHandler(shown), updateHandler(shown, sent));
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    for (const [label, was] of [
      ['Fun slash commands', true],
      ['Reactions', false],
      ['Birthdays', false],
      ['Random songs', false],
    ] as const) {
      const toggle = guild.getByRole('switch', { name: label });
      expect(toggle).toHaveAttribute('aria-checked', String(was));
      await user.click(toggle);
      await waitFor(() => {
        expect(toggle).toHaveAttribute('aria-checked', String(!was));
      });
    }

    expect(sent).toEqual([{ commands_enabled: false }, { reactions_enabled: true }, { birthdays_enabled: true }, { songs_enabled: true }]);
  });

  it('picks the channel for timed posts by name, or none', async () => {
    const sent: UpdateGuild[] = [];
    const shown = aGuild();
    server.use(admin(), guildsHandler([shown]), channelsHandler(shown), updateHandler(shown, sent));
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');
    const picker = guild.getByRole('combobox', { name: 'Channel for timed posts' });
    await guild.findByRole('option', { name: '#music' });

    await user.selectOptions(picker, '#music');
    await waitFor(() => {
      expect(picker).toHaveDisplayValue('#music');
    });
    await user.selectOptions(picker, 'No channel');
    await waitFor(() => {
      expect(picker).toHaveDisplayValue('No channel');
    });

    expect(sent).toEqual([{ post_channel_id: '12' }, { post_channel_id: null }]);
    expect(guild.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('flags a saved channel the bot cannot post in any more', async () => {
    const saved = aGuild({ post_channel_id: '99' });
    server.use(admin(), guildsHandler([saved]), channelsHandler(saved));
    renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    expect(await guild.findByText('The saved channel no longer exists, or the bot cannot post in it.')).toBeInTheDocument();
    expect(guild.getByRole('combobox', { name: 'Channel for timed posts' })).toHaveDisplayValue('Unavailable channel');
  });

  it('still clears the saved channel when Discord cannot be asked', async () => {
    const sent: UpdateGuild[] = [];
    const saved = aGuild({ post_channel_id: '11' });
    const down = http.get(apiUrl(getListGuildChannelsUrl(saved.id)), () => problemResponse(aProblem(502, 'upstream')));
    server.use(admin(), guildsHandler([saved]), down, updateHandler(saved, sent));
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    expect(await guild.findByRole('alert')).toHaveTextContent('The channels could not be read from Discord.');
    const picker = guild.getByRole('combobox', { name: 'Channel for timed posts' });
    expect(picker).toHaveDisplayValue('Saved channel');
    expect(guild.queryByText(/no longer exists/)).not.toBeInTheDocument();
    await user.selectOptions(picker, 'No channel');
    await waitFor(() => {
      expect(picker).toHaveDisplayValue('No channel');
    });
    expect(sent).toEqual([{ post_channel_id: null }]);
    await user.click(guild.getByRole('switch', { name: 'Reactions' }));
    await waitFor(() => {
      expect(guild.getByRole('switch', { name: 'Reactions' })).toBeChecked();
    });
  });

  it('offers to ask Discord for the channels again', async () => {
    const url = apiUrl(getListGuildChannelsUrl(aGuild().id));
    const down = http.get(url, () => problemResponse(aProblem(403, 'forbidden')), { once: true });
    server.use(admin(), guildsHandler([aGuild()]), channelsHandler(aGuild()));
    server.use(down);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    await user.click(await guild.findByRole('button', { name: 'Try again' }));

    expect(await guild.findByRole('option', { name: '#music' })).toBeInTheDocument();
    expect(guild.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('does not ask Discord for the channels again after a saved setting', async () => {
    let asked = 0;
    const channelsUrl = apiUrl(getListGuildChannelsUrl(aGuild().id));
    const listed = http.get(channelsUrl, () => {
      asked += 1;
      return HttpResponse.json(channels);
    });
    const sent: UpdateGuild[] = [];
    const shown = aGuild();
    server.use(admin(), guildsHandler([shown]), updateHandler(shown, sent), listed);
    const { queryClient, user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');
    await guild.findByRole('option', { name: '#music' });

    await user.click(guild.getByRole('switch', { name: 'Reactions' }));
    await waitFor(() => {
      expect(sent).toHaveLength(1);
      expect(queryClient.isMutating() + queryClient.isFetching()).toBe(0);
    });

    expect(asked).toBe(1);
  });

  it('keeps the list and the picker when reading them again fails', async () => {
    let isDown = false;
    const guildsUrl = apiUrl(getListGuildsUrl());
    const channelsUrl = apiUrl(getListGuildChannelsUrl(aGuild().id));
    const refusal = aProblem(403, 'forbidden');
    const outage = aProblem(502, 'upstream');
    const lists = http.get(guildsUrl, () => (isDown ? problemResponse(refusal) : HttpResponse.json([aGuild()])));
    const listed = http.get(channelsUrl, () => (isDown ? problemResponse(outage) : HttpResponse.json(channels)));
    server.use(admin(), lists, listed);
    const { queryClient } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');
    await guild.findByRole('option', { name: '#music' });

    isDown = true;
    await act(async () => {
      await queryClient.refetchQueries();
      // The query client tells components on a later tick.
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    expect(guild.getByRole('option', { name: '#music' })).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('says when a setting was not saved, and leaves it as it was', async () => {
    const failure = aProblem(500, 'internal');
    const url = apiUrl(getUpdateGuildUrl(aGuild().id));
    const refused = http.patch(url, () => problemResponse(failure));
    server.use(admin(), guildsHandler([aGuild()]), channelsHandler(aGuild()), refused);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    await user.click(guild.getByRole('switch', { name: 'Reactions' }));

    expect(await guild.findByRole('alert')).toBeInTheDocument();
    expect(guild.getByRole('switch', { name: 'Reactions' })).not.toBeChecked();
  });
});

describe('a silence on a Guild card', () => {
  // 22:00 on a Sunday in Paris.
  const silent = aGuild({ silenced_until: '2026-12-27T21:00:00Z' });

  it('shows until when, and ends it', async () => {
    let ended = 0;
    const listed = [silent];
    const end = http.delete(apiUrl(getEndSilenceUrl(silent.id)), () => {
      ended += 1;
      listed[0] = { ...silent, silenced_until: null };
      return new HttpResponse(null, { status: 204 });
    });
    server.use(admin(), guildsHandler(listed), channelsHandler(silent), end);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');
    expect(guild.getByText('Silent until Sunday 10:00 PM')).toBeInTheDocument();

    await user.click(guild.getByRole('button', { name: 'End the silence' }));

    await waitFor(() => {
      expect(guild.queryByText(/Silent until/)).not.toBeInTheDocument();
    });
    expect(guild.queryByRole('button', { name: 'End the silence' })).not.toBeInTheDocument();
    expect(ended).toBe(1);
  });

  it('says in French when the silence could not be ended, and keeps it', async () => {
    const refused = http.delete(apiUrl(getEndSilenceUrl(silent.id)), () => problemResponse(aProblem(500, 'internal')));
    server.use(admin('fr'), guildsHandler([silent]), channelsHandler(silent), refused);
    const { user } = renderApp('/admin/discord');
    const guild = await card('Book Club');

    await user.click(guild.getByRole('button', { name: 'Mettre fin au silence' }));

    expect(await guild.findByRole('alert')).toBeInTheDocument();
    expect(guild.getByText('Silence jusqu’à dimanche 22:00')).toBeInTheDocument();
  });

  it('forgets an earlier refusal once another change is made', async () => {
    const refused = http.patch(apiUrl(getUpdateGuildUrl(silent.id)), () => problemResponse(aProblem(500, 'internal')));
    const end = http.delete(apiUrl(getEndSilenceUrl(silent.id)), () => new HttpResponse(null, { status: 204 }));
    server.use(admin(), guildsHandler([silent]), channelsHandler(silent), refused, end);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    await user.click(guild.getByRole('switch', { name: 'Reactions' }));
    expect(await guild.findByRole('alert')).toBeInTheDocument();
    await user.click(guild.getByRole('button', { name: 'End the silence' }));

    await waitFor(() => {
      expect(guild.queryByRole('alert')).not.toBeInTheDocument();
    });
  });

  it('is not mentioned on a Guild that is not silent', async () => {
    server.use(admin(), guildsHandler([aGuild()]), channelsHandler(aGuild()));
    renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    expect(guild.queryByRole('button', { name: 'End the silence' })).not.toBeInTheDocument();
  });
});

describe('the next random song on a Guild card', () => {
  // 14:30 on a Tuesday in Paris.
  const singing = aGuild({ songs_enabled: true, next_song_at: '2027-01-05T13:30:00Z' });

  it('shows when it is, and picks another time', async () => {
    const picked = { ...singing, next_song_at: '2027-01-08T17:05:00Z' };
    const reset = http.post(apiUrl(getResetNextSongUrl(singing.id)), () => {
      server.use(guildsHandler([picked]));
      return HttpResponse.json(picked);
    });
    server.use(admin(), guildsHandler([singing]), channelsHandler(singing), reset);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');
    expect(guild.getByText('Next random song: Tuesday, January 5 at 2:30 PM')).toBeInTheDocument();

    await user.click(guild.getByRole('button', { name: 'Pick another time' }));

    expect(await guild.findByText('Next random song: Friday, January 8 at 6:05 PM')).toBeInTheDocument();
  });

  it('says in French when another time could not be picked, and keeps this one', async () => {
    const refused = http.post(apiUrl(getResetNextSongUrl(singing.id)), () => problemResponse(aProblem(500, 'internal')));
    server.use(admin('fr'), guildsHandler([singing]), channelsHandler(singing), refused);
    const { user } = renderApp('/admin/discord');
    const guild = await card('Book Club');

    await user.click(guild.getByRole('button', { name: 'Choisir un autre moment' }));

    expect(await guild.findByRole('alert')).toBeInTheDocument();
    expect(guild.getByText(/Prochaine chanson au hasard.: mardi 5 janvier à 14:30/)).toBeInTheDocument();
  });

  it('is not mentioned on a Guild with random songs off', async () => {
    server.use(admin(), guildsHandler([aGuild()]), channelsHandler(aGuild()));
    renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');

    expect(guild.queryByRole('button', { name: 'Pick another time' })).not.toBeInTheDocument();
  });
});

describe('deleting a Guild the bot has left', () => {
  const left = aGuild({ name: 'Atlas', left_at: '2026-12-01T10:00:00Z' });

  it('asks first, then removes the card', async () => {
    let deletions = 0;
    const listed = [left];
    const deletion = http.delete(apiUrl(getDeleteGuildUrl(left.id)), () => {
      deletions += 1;
      listed.length = 0;
      return new HttpResponse(null, { status: 204 });
    });
    server.use(admin(), guildsHandler(listed), deletion);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Atlas');
    // Nothing to set on a Guild the bot is not in.
    expect(guild.queryByRole('switch')).not.toBeInTheDocument();

    await user.click(guild.getByRole('button', { name: 'Delete' }));
    const dialog = await screen.findByRole('alertdialog', { name: 'Delete Atlas?' });
    await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(deletions).toBe(0);

    await user.click(guild.getByRole('button', { name: 'Delete' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Delete for good' }));

    expect(await screen.findByText('The bot is not in any guild yet.')).toBeInTheDocument();
    expect(deletions).toBe(1);
  });

  it('shows choices at once, stays usable, and saves them one after the other', async () => {
    const guild = aGuild({ reactions_enabled: false, songs_enabled: false });
    const held = aHold();
    const sent: UpdateGuild[] = [];
    let saved = guild;
    const update = http.patch(apiUrl(getUpdateGuildUrl(guild.id)), async ({ request }) => {
      const change = (await request.json()) as UpdateGuild;
      sent.push(change);
      if (sent.length === 1) await held.released;
      saved = { ...saved, ...(change as Partial<Guild>) };
      return HttpResponse.json(saved);
    });
    server.use(admin(), guildsHandler([guild]), channelsHandler(guild), update);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const shown = await card(guild.name);
    const reactions = shown.getByRole('switch', { name: 'Reactions' });
    const songs = shown.getByRole('switch', { name: 'Random songs' });

    await user.click(reactions);
    expect(reactions).toBeChecked();
    await user.click(songs);
    expect(songs).toBeChecked();
    expect(reactions).toBeChecked();
    // Time for a second request to leave, were it going to.
    await delay(50);
    expect(sent).toEqual([{ reactions_enabled: true }]);
    held.release();

    await waitFor(() => {
      expect(sent).toEqual([{ reactions_enabled: true }, { songs_enabled: true }]);
    });
  });

  it('flips a choice back when it is refused, and says why', async () => {
    const guild = aGuild({ reactions_enabled: false });
    const held = aHold();
    const update = http.patch(apiUrl(getUpdateGuildUrl(guild.id)), async () => {
      await held.released;
      return problemResponse(aProblem(403, 'forbidden'));
    });
    server.use(admin(), guildsHandler([guild]), channelsHandler(guild), update);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const shown = await card(guild.name);
    const reactions = shown.getByRole('switch', { name: 'Reactions' });

    await user.click(reactions);
    expect(reactions).toBeChecked();
    held.release();

    expect(await shown.findByRole('alert')).toBeVisible();
    expect(reactions).not.toBeChecked();
  });

  it('says why a deletion was refused without waiting for the list', async () => {
    const held = aHold();
    let lists = 0;
    const list = http.get(apiUrl(getListGuildsUrl()), async () => {
      lists += 1;
      if (lists > 1) await held.released;
      return HttpResponse.json([left]);
    });
    const refused = http.delete(apiUrl(getDeleteGuildUrl(left.id)), () => problemResponse(aProblem(409, 'guild_joined')));
    server.use(admin(), list, refused);
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Atlas');

    await user.click(guild.getByRole('button', { name: 'Delete' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Delete for good' }));

    expect(await guild.findByRole('alert')).toHaveTextContent('The bot is still in this guild.');
    held.release();
  });

  it('shows the refusal and the Guild again when the bot has come back', async () => {
    let lists = 0;
    const list = http.get(apiUrl(getListGuildsUrl()), () => {
      lists += 1;
      return HttpResponse.json([lists === 1 ? left : { ...left, left_at: null }]);
    });
    const refused = http.delete(apiUrl(getDeleteGuildUrl(left.id)), () => problemResponse(aProblem(409, 'guild_joined')));
    server.use(admin(), list, refused, channelsHandler(left));
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Atlas');

    await user.click(guild.getByRole('button', { name: 'Delete' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Delete for good' }));

    expect(await guild.findByRole('alert')).toHaveTextContent('The bot is still in this guild.');
    expect(await guild.findByRole('switch', { name: 'Reactions' })).toBeInTheDocument();
  });
});

const allClubsAt = apiUrl(getListAllBookClubsUrl());

describe('the Book club of a Guild', () => {
  it('is picked by name, or none', async () => {
    const sent: UpdateGuild[] = [];
    const shown = aGuild();
    server.use(
      admin(),
      guildsHandler([shown]),
      channelsHandler(shown),
      updateHandler(shown, sent),
      http.get(allClubsAt, () => HttpResponse.json([{ id: 'c1', name: 'Les mardis', people: 3, organisers: ['Ada'] }])),
    );
    const { user } = renderApp('/admin/discord', { languages: ['en'] });
    const guild = await card('Book Club');
    await guild.findByRole('option', { name: 'Les mardis' });

    await user.selectOptions(guild.getByRole('combobox', { name: 'Book club whose meetings are posted' }), 'c1');

    await waitFor(() => {
      expect(sent).toEqual([{ book_club_id: 'c1' }]);
    });
  });
});
