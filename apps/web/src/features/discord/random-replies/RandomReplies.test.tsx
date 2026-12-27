import { screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCreateRandomReplyUrl,
  getDeleteRandomReplyUrl,
  getListGuildsUrl,
  getListRandomRepliesUrl,
  getReplaceRandomReplyUrl,
  type Language,
  type RandomReply,
  type RandomReplyInput,
} from '@shelf/contract';
import { NNBSP } from '@shelf/shared';

import { aMe, apiUrl, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

function aReply(overrides: Partial<RandomReply> = {}): RandomReply {
  return { id: 'reply-tea', reply: 'Milk first', all_guilds: true, guild_ids: [], ...overrides };
}

const rain = aReply({ id: 'reply-rain', reply: 'Umbrella', all_guilds: false });

/** The API holding these Random replies, recording what is written to it. */
function api(replies: RandomReply[], language: Language = 'en') {
  const state = { replies, sent: [] as RandomReplyInput[], deleted: [] as string[] };
  const create = async ({ request }: { request: Request }) => {
    const input = (await request.json()) as RandomReplyInput;
    state.sent.push(input);
    const reply = { id: 'reply-new', ...input };
    state.replies = [...state.replies, reply];
    return HttpResponse.json(reply, { status: 201 });
  };
  const changes = replies.flatMap(({ id }) => [
    http.put(apiUrl(getReplaceRandomReplyUrl(id)), async ({ request }) => {
      const input = (await request.json()) as RandomReplyInput;
      state.sent.push(input);
      state.replies = state.replies.map((other) => (other.id === id ? { id, ...input } : other));
      return HttpResponse.json({ id, ...input });
    }),
    http.delete(apiUrl(getDeleteRandomReplyUrl(id)), () => {
      state.deleted.push(id);
      state.replies = state.replies.filter((other) => other.id !== id);
      return new HttpResponse(null, { status: 204 });
    }),
  ]);
  const guildsUrl = apiUrl(getListGuildsUrl());
  const listUrl = apiUrl(getListRandomRepliesUrl());
  const postUrl = apiUrl(getCreateRandomReplyUrl());
  server.use(
    meHandler(aMe({ role: 'admin', language })),
    http.get(guildsUrl, () => HttpResponse.json([])),
    http.get(listUrl, () => HttpResponse.json(state.replies)),
    http.post(postUrl, create),
    ...changes,
  );
  return state;
}

describe('the Random replies', () => {
  it('are reached from the Discord section, with their text and Guilds', async () => {
    api([aReply(), rain]);
    const { router, user } = renderApp('/admin/discord', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Random replies' }));

    const link = await screen.findByRole('link', { name: 'Milk first' });
    const tea = link.closest('li') as HTMLElement;
    expect(within(tea).getByText('All guilds')).toBeInTheDocument();
    expect(screen.getByText('Shows nowhere')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/random-replies');
  });

  it('are filtered by text', async () => {
    api([aReply(), rain]);
    renderApp('/admin/discord/random-replies?q=umbrel', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Umbrella' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Milk first' })).not.toBeInTheDocument();
  });

  it('are written with a text', async () => {
    const state = api([]);
    const { router, user } = renderApp('/admin/discord/random-replies', { languages: ['en'] });
    await user.click(await screen.findByRole('link', { name: 'New random reply' }));

    await user.click(await screen.findByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Enter a text.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);

    await user.type(screen.getByRole('textbox', { name: 'Text' }), 'So it goes');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('link', { name: 'So it goes' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/random-replies');
    expect(state.sent).toEqual([{ reply: 'So it goes', all_guilds: true, guild_ids: [] }]);
  });

  it('are edited as they are', async () => {
    const state = api([aReply()]);
    const { user } = renderApp('/admin/discord/random-replies/reply-tea', { languages: ['en'] });

    await user.type(await screen.findByRole('textbox', { name: 'Text' }), '!');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('link', { name: 'Milk first!' })).toBeInTheDocument();
    expect(state.sent).toEqual([{ reply: 'Milk first!', all_guilds: true, guild_ids: [] }]);
  });

  it('are deleted once confirmed, in French too', async () => {
    const state = api([aReply()], 'fr');
    const { user } = renderApp('/admin/discord/random-replies/reply-tea');

    await user.click(await screen.findByRole('button', { name: 'Supprimer' }));
    const dialog = await screen.findByRole('alertdialog', { name: `Supprimer la réponse au hasard «${NNBSP}Milk first${NNBSP}»${NNBSP}?` });
    await user.click(within(dialog).getByRole('button', { name: 'Supprimer pour de bon' }));

    expect(await screen.findByText('Aucune réponse au hasard pour le moment.')).toBeInTheDocument();
    expect(state.deleted).toEqual(['reply-tea']);
  });
});
