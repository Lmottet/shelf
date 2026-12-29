import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCreateCommandReplyUrl,
  getDeleteCommandReplyUrl,
  getListCommandRepliesUrl,
  getListGuildChannelsUrl,
  getListGuildsUrl,
  getReplaceCommandReplyUrl,
  type CommandReply,
  type CommandReplyInput,
  type Language,
  type ReplyCommand,
} from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { fakeContent } from '@/test/fake-content';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const cry: ReplyCommand = { name: 'cry', fr: 'Pleure', en: 'Cries' };
const meow: ReplyCommand = { name: 'meow', fr: 'Miaule', en: 'Meows' };
/** A command this app was not built with: it only comes from the API. */
const howl: ReplyCommand = { name: 'howl', fr: 'Hurle', en: 'Howls' };

function aReply(overrides: Partial<CommandReply> = {}): CommandReply {
  return { id: 'reply-sniff', command: 'cry', reply: 'Sniff', all_guilds: true, guild_ids: [], ...overrides };
}

const purr = aReply({ id: 'reply-purr', command: 'meow', reply: 'Purr' });

/** The API holding these replies, recording what is written to it. */
function api(replies: CommandReply[], language: Language = 'en') {
  const { state, handlers } = fakeContent<CommandReplyInput, CommandReply>(
    replies,
    { list: getListCommandRepliesUrl(), create: getCreateCommandReplyUrl(), replace: getReplaceCommandReplyUrl, remove: getDeleteCommandReplyUrl },
    { newId: 'reply-new', listed: (held) => ({ commands: [cry, meow, howl], replies: held }) },
  );
  const guildsUrl = apiUrl(getListGuildsUrl());
  const channelsUrl = apiUrl(getListGuildChannelsUrl('none'));
  server.use(
    meHandler(aMe({ role: 'admin', language })),
    http.get(guildsUrl, () => HttpResponse.json([])),
    http.get(channelsUrl, () => HttpResponse.json([])),
    ...handlers,
  );
  return state;
}

/** The replies under a command's heading. */
async function group(name: RegExp) {
  return within(await screen.findByRole('list', { name }));
}

describe('the list of Command replies', () => {
  it('is reached from the Discord section, grouped under each command and what it does', async () => {
    api([aReply(), purr]);
    const { router, user } = renderApp('/admin/discord', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Command replies' }));

    const crying = await group(/\/cry Cries/);
    expect(crying.getByRole('link', { name: 'Sniff' })).toBeInTheDocument();
    const meowing = await group(/\/meow Meows/);
    expect(meowing.getByRole('link', { name: 'Purr' })).toBeInTheDocument();
    expect(screen.queryByRole('list', { name: /howl/ })).not.toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/command-replies');
  });

  it('is filtered by text, leaving out the commands with nothing matching', async () => {
    api([aReply(), purr]);
    const { user } = renderApp('/admin/discord/command-replies', { languages: ['en'] });

    await user.type(await screen.findByRole('searchbox', { name: 'Filter' }), 'pur');

    await waitFor(() => {
      expect(screen.queryByRole('list', { name: /cry/ })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('link', { name: 'Purr' })).toBeInTheDocument();
  });

  it('says in French what a command does', async () => {
    api([purr], 'fr');
    renderApp('/admin/discord/command-replies');

    expect(await screen.findByRole('list', { name: /\/meow Miaule/ })).toBeInTheDocument();
  });
});

describe('writing a Command reply', () => {
  it('creates one for a command the API names, then shows it under it', async () => {
    const state = api([]);
    const { router, user } = renderApp('/admin/discord/command-replies', { languages: ['en'] });
    await user.click(await screen.findByRole('link', { name: 'New reply' }));

    await user.type(await screen.findByRole('textbox', { name: 'Text' }), 'Awoo');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Choose a command.')).toBeInTheDocument();
    expect(state.sent).toEqual([]);

    await user.click(screen.getByRole('radio', { name: '/howl Howls' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));

    const under = await group(/\/howl Howls/);
    expect(under.getByRole('link', { name: 'Awoo' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/discord/command-replies');
    expect(state.sent).toEqual([{ command: 'howl', reply: 'Awoo', all_guilds: true, guild_ids: [] }]);
  });

  it('moves a reply to another command', async () => {
    const state = api([aReply()]);
    const { user } = renderApp('/admin/discord/command-replies/reply-sniff', { languages: ['en'] });

    expect(await screen.findByRole('radio', { name: '/cry Cries' })).toBeChecked();
    await user.click(screen.getByRole('radio', { name: '/meow Meows' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));

    const under = await group(/\/meow Meows/);
    expect(under.getByRole('link', { name: 'Sniff' })).toBeInTheDocument();
    expect(state.sent).toEqual([{ command: 'meow', reply: 'Sniff', all_guilds: true, guild_ids: [] }]);
  });

  it('confirms a deletion, naming the command', async () => {
    const state = api([aReply(), purr]);
    const { user } = renderApp('/admin/discord/command-replies/reply-sniff', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Delete' }));
    const dialog = await screen.findByRole('alertdialog', { name: 'Delete the /cry reply “Sniff”?' });
    await user.click(within(dialog).getByRole('button', { name: 'Delete for good' }));

    expect(await screen.findByRole('link', { name: 'Purr' })).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByRole('link', { name: 'Sniff' })).not.toBeInTheDocument();
    });
    expect(state.deleted).toEqual(['reply-sniff']);
  });

  it('offers to try again when the commands could not be read', async () => {
    api([]);
    const refusal = aProblem(403, 'forbidden');
    const url = apiUrl(getListCommandRepliesUrl());
    server.use(http.get(url, () => problemResponse(refusal), { once: true }));
    const { user } = renderApp('/admin/discord/command-replies/new', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('radio', { name: '/cry Cries' })).toBeInTheDocument();
  });

  it('shows the not-found page for a reply that is gone', async () => {
    api([aReply()]);
    renderApp('/admin/discord/command-replies/reply-gone', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Back to home' })).toBeInTheDocument();
  });
});
