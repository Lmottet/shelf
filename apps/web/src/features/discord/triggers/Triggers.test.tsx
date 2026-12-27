import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCreateTriggerUrl,
  getDeleteTriggerUrl,
  getListGuildsUrl,
  getListTriggersUrl,
  getReplaceTriggerUrl,
  type Language,
  type Trigger,
  type TriggerInput,
} from '@shelf/contract';
import { NNBSP } from '@shelf/shared';

import { aMe, apiUrl, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

function aTrigger(overrides: Partial<Trigger> = {}): Trigger {
  return { id: 'trigger-tea', keywords: ['teapot', 'kettle on'], reply: 'Milk first', all_guilds: true, guild_ids: [], ...overrides };
}

const rain = aTrigger({ id: 'trigger-rain', keywords: ['drizzle'], reply: 'Umbrella', all_guilds: false });

/** The API holding these Triggers, recording what is written to it. */
function api(triggers: Trigger[], language: Language = 'en') {
  const state = { triggers, sent: [] as TriggerInput[], deleted: [] as string[] };
  const create = async ({ request }: { request: Request }) => {
    const input = (await request.json()) as TriggerInput;
    state.sent.push(input);
    const trigger = { id: 'trigger-new', ...input };
    state.triggers = [...state.triggers, trigger];
    return HttpResponse.json(trigger, { status: 201 });
  };
  const changes = triggers.flatMap(({ id }) => [
    http.put(apiUrl(getReplaceTriggerUrl(id)), async ({ request }) => {
      const input = (await request.json()) as TriggerInput;
      state.sent.push(input);
      state.triggers = state.triggers.map((other) => (other.id === id ? { id, ...input } : other));
      return HttpResponse.json({ id, ...input });
    }),
    http.delete(apiUrl(getDeleteTriggerUrl(id)), () => {
      state.deleted.push(id);
      state.triggers = state.triggers.filter((other) => other.id !== id);
      return new HttpResponse(null, { status: 204 });
    }),
  ]);
  const guildsUrl = apiUrl(getListGuildsUrl());
  const listUrl = apiUrl(getListTriggersUrl());
  const postUrl = apiUrl(getCreateTriggerUrl());
  server.use(
    meHandler(aMe({ role: 'admin', language })),
    http.get(guildsUrl, () => HttpResponse.json([])),
    http.get(listUrl, () => HttpResponse.json(state.triggers)),
    http.post(postUrl, create),
    ...changes,
  );
  return state;
}

async function line(name: string) {
  const link = await screen.findByRole('link', { name });
  return within(link.closest('li') as HTMLElement);
}

describe('the Triggers', () => {
  it('are reached from the Discord section, with their keywords, reply and Guilds', async () => {
    api([aTrigger(), rain]);
    const { router, user } = renderApp('/admin/discord', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Triggers' }));

    const tea = await line('teapot, kettle on');
    expect(tea.getByText('Milk first')).toBeInTheDocument();
    expect(tea.getByText('All guilds')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/triggers');
    expect(screen.getByText('Shows nowhere')).toBeInTheDocument();
  });

  it('are filtered by keyword or reply', async () => {
    api([aTrigger(), rain]);
    renderApp('/admin/discord/triggers?q=umbrel', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'drizzle' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'teapot, kettle on' })).not.toBeInTheDocument();
  });

  it('are written one keyword a line, blank lines dropped', async () => {
    const state = api([]);
    const { router, user } = renderApp('/admin/discord/triggers', { languages: ['en'] });
    await user.click(await screen.findByRole('link', { name: 'New trigger' }));
    const keywords = await screen.findByRole('textbox', { name: 'Keywords' });

    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Enter at least one keyword.')).toBeInTheDocument();
    expect(screen.getByText('Enter a reply.')).toBeInTheDocument();

    await user.type(keywords, 'a');
    await user.type(screen.getByRole('textbox', { name: 'Reply' }), 'Stone fruit');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Each keyword must be 2 to 100 characters.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);

    await user.clear(keywords);
    await user.type(keywords, ' plum {Enter}{Enter}stone fruit{Enter}plum{Enter}');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('link', { name: 'plum, stone fruit' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/triggers');
    expect(state.sent).toEqual([{ keywords: ['plum', 'stone fruit'], reply: 'Stone fruit', all_guilds: true, guild_ids: [] }]);
  });

  it('take no more than 20 keywords', async () => {
    const state = api([]);
    const { user } = renderApp('/admin/discord/triggers/new', { languages: ['en'] });

    // Pasted: typing this takes seconds.
    await user.click(await screen.findByRole('textbox', { name: 'Keywords' }));
    await user.paste(Array.from({ length: 21 }, (_, n) => `word ${String(n)}`).join('\n'));
    await user.type(screen.getByRole('textbox', { name: 'Reply' }), 'Too many');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('A trigger takes 20 keywords at most.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);
  });

  it('are edited as they are', async () => {
    const state = api([aTrigger()]);
    const { user } = renderApp('/admin/discord/triggers/trigger-tea', { languages: ['en'] });

    expect(await screen.findByRole('textbox', { name: 'Keywords' })).toHaveValue('teapot\nkettle on');
    await user.type(screen.getByRole('textbox', { name: 'Reply' }), '!');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(state.sent).toEqual([{ keywords: ['teapot', 'kettle on'], reply: 'Milk first!', all_guilds: true, guild_ids: [] }]);
    });
  });

  it('are deleted once confirmed, named by their first keyword, in French too', async () => {
    const state = api([aTrigger()], 'fr');
    const { user } = renderApp('/admin/discord/triggers/trigger-tea');

    await user.click(await screen.findByRole('button', { name: 'Supprimer' }));
    const dialog = await screen.findByRole('alertdialog', { name: `Supprimer le déclencheur «${NNBSP}teapot${NNBSP}»${NNBSP}?` });
    await user.click(within(dialog).getByRole('button', { name: 'Supprimer pour de bon' }));

    expect(await screen.findByText('Aucun déclencheur pour le moment.')).toBeInTheDocument();
    expect(state.deleted).toEqual(['trigger-tea']);
  });
});
