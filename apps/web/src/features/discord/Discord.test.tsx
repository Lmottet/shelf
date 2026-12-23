import { screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getListGuildsUrl, type Guild } from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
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
    ...overrides,
  };
}

function guildsHandler(guilds: Guild[]) {
  return http.get(apiUrl(getListGuildsUrl()), () => HttpResponse.json(guilds));
}

const admin = () => meHandler(aMe({ role: 'admin' }));

describe('the Discord section of the Admin area', () => {
  it('is reached from the Admin page and lists the Guilds as the API orders them', async () => {
    server.use(admin(), guildsHandler([aGuild(), aGuild({ id: 'left', name: 'Atlas', left_at: '2026-12-01T10:00:00Z' })]));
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
    server.use(admin(), guildsHandler([]));
    renderApp('/admin/discord');

    expect(await screen.findByText('Le bot n’est encore dans aucune Guilde.')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Guildes' })).toBeInTheDocument();
  });

  it('shows why the Guilds could not be read', async () => {
    const refusal = aProblem(403, 'forbidden');
    const refused = http.get(apiUrl(getListGuildsUrl()), () => problemResponse(refusal));
    server.use(admin(), refused);
    renderApp('/admin/discord', { languages: ['en'] });

    expect(await screen.findByRole('alert')).toBeInTheDocument();
  });

  it('sends other Users home', async () => {
    server.use(meHandler(aMe({ role: 'member' })));
    const { router } = renderApp('/admin/discord', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});
