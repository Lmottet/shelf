import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAcceptSuggestionUrl,
  getCreateTagUrl,
  getDeleteTagUrl,
  getListPendingSuggestionsUrl,
  getListTagsUrl,
  getListUsersUrl,
  getRejectSuggestionUrl,
  getUpdateTagUrl,
} from '@shelf/contract';
import type { ListedTag, TagSuggestion } from '@shelf/contract/model';

import { aHold, aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };

const aTag = (name: string, more: Partial<ListedTag> = {}): ListedTag => ({
  id: name.toLowerCase(),
  name,
  color: '#55705a',
  is_mood: false,
  is_spoiler: false,
  in_use: false,
  ...more,
});

const aSuggestion = (name: string, more: Partial<TagSuggestion> = {}): TagSuggestion => ({
  id: name.toLowerCase(),
  name,
  suggested_by: 'grace',
  status: 'pending',
  created_at: '2026-12-12T10:00:00Z',
  ...more,
});

const conflict = () => problemResponse(aProblem(409, 'conflict'));
const userList = [
  { id: 'grace', email: 'grace@example.com', display_name: 'Grace', role: 'member', created_at: '2026-01-01T00:00:00Z' },
  { id: 'linus', email: 'linus@example.com', display_name: null, role: 'member', created_at: '2026-01-01T00:00:00Z' },
];
const tagsUrl = apiUrl(getListTagsUrl());
const newTagUrl = apiUrl(getCreateTagUrl());
const updateUrl = apiUrl(getUpdateTagUrl(':id'));
const removalUrl = apiUrl(getDeleteTagUrl(':id'));
const pendingUrl = apiUrl(getListPendingSuggestionsUrl());
const acceptUrl = apiUrl(getAcceptSuggestionUrl(':id'));
const rejectUrl = apiUrl(getRejectSuggestionUrl(':id'));
const usersUrl = apiUrl(getListUsersUrl());

/** An API holding Tags and waiting Suggestions, and what was sent to it. */
function fakeApi({ tags = [] as ListedTag[], pending = [] as TagSuggestion[] } = {}) {
  const held = { tags, pending, sent: [] as unknown[], areNamesDown: false, isDecidedElsewhere: false, acceptHold: null as Promise<unknown> | null };
  const isTaken = (name: unknown) => held.tags.some((tag) => tag.name.toLowerCase() === String(name).toLowerCase());
  const decide = (id: unknown) => {
    held.pending = held.pending.filter((suggestion) => suggestion.id !== id);
    return held.isDecidedElsewhere ? problemResponse(aProblem(409, 'already_decided')) : null;
  };
  const create = async ({ request }: { request: Request }) => {
    const body = (await request.json()) as ListedTag;
    held.sent.push({ create: body });
    if (isTaken(body.name)) return conflict();
    const tag = aTag(body.name, body);
    held.tags.push(tag);
    return HttpResponse.json(tag, { status: 201 });
  };
  const update = async ({ request, params: { id } }: { request: Request; params: { id?: unknown } }) => {
    const body = (await request.json()) as Partial<ListedTag>;
    held.sent.push({ update: body });
    if (body.name !== undefined && isTaken(body.name)) return conflict();
    held.tags = held.tags.map((tag) => (tag.id === id ? { ...tag, ...body } : tag));
    return HttpResponse.json(held.tags.find((tag) => tag.id === id));
  };
  const accept = async ({ request, params: { id } }: { request: Request; params: { id?: unknown } }) => {
    const body = (await request.json()) as ListedTag;
    held.sent.push({ accept: body });
    await held.acceptHold;
    const isRefused = !held.isDecidedElsewhere && isTaken(body.name);
    return isRefused ? conflict() : (decide(id) ?? HttpResponse.json(aTag(body.name, body), { status: 201 }));
  };

  server.use(
    meHandler(aMe({ language: 'en', role: 'admin' })),
    http.get(tagsUrl, () => HttpResponse.json(held.tags)),
    http.post(newTagUrl, create),
    http.patch(updateUrl, update),
    http.delete(removalUrl, ({ params: { id } }) => {
      held.sent.push({ delete: id });
      held.tags = held.tags.filter((tag) => tag.id !== id);
      return new HttpResponse(null, { status: 204 });
    }),
    http.get(pendingUrl, () => HttpResponse.json(held.pending)),
    http.post(acceptUrl, accept),
    http.post(rejectUrl, ({ params: { id } }) => {
      held.sent.push({ reject: id });
      return decide(id) ?? HttpResponse.json({ status: 'rejected' });
    }),
    http.get(usersUrl, () => (held.areNamesDown ? problemResponse(aProblem(500, 'internal')) : HttpResponse.json(userList))),
  );
  return held;
}

const tags = () => renderApp('/admin/catalogue/tags', en);
const suggestions = () => renderApp('/admin/catalogue/suggestions', en);
const button = (name: string) => screen.findByRole('button', { name });
const inDialog = async () => within(await screen.findByRole('dialog'));
const namesUnder = (title: string) =>
  within(screen.getByRole('region', { name: title }))
    .getAllByRole('listitem')
    .map((row) => row.querySelector('p')?.textContent);

describe('Admin Tags', () => {
  it('lists Tags by name, Moods apart, spoilers marked', async () => {
    fakeApi({ tags: [aTag('Twist', { is_spoiler: true }), aTag('Cosy'), aTag('Hopeful', { is_mood: true })] });
    tags();
    await screen.findByRole('region', { name: 'Tags' });
    expect(namesUnder('Tags')).toEqual(['Cosy', 'TwistSpoiler']);
    expect(namesUnder('Moods')).toEqual(['Hopeful']);
  });

  it('offers to add the first Tag, on the first colour', async () => {
    const api = fakeApi();
    const { user } = tags();
    await user.click(await button('Add the first tag'));
    const dialog = await inDialog();
    await user.type(dialog.getByLabelText('Name'), ' Cosy ');
    await user.click(dialog.getByRole('switch', { name: 'Mood' }));
    await user.click(dialog.getByRole('button', { name: 'Add' }));
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
    expect(namesUnder('Moods')).toEqual(['Cosy']);
    expect(api.sent).toEqual([{ create: { name: 'Cosy', color: '#a04d35', is_spoiler: false, is_mood: true } }]);
  });

  it('asks for a name, and says one is taken under the field', async () => {
    const api = fakeApi({ tags: [aTag('Cosy')] });
    const { user } = tags();
    await user.click(await button('New tag'));
    const dialog = await inDialog();
    await user.click(dialog.getByRole('button', { name: 'Add' }));
    expect(await dialog.findByText('Write a name.')).toBeInTheDocument();
    expect(api.sent).toEqual([]);
    await user.type(dialog.getByLabelText('Name'), 'cosy');
    await user.click(dialog.getByRole('button', { name: 'Add' }));
    expect(await dialog.findByText('A tag with this name already exists.')).toBeInTheDocument();
    expect(dialog.getByLabelText('Name')).toHaveAttribute('aria-invalid', 'true');
  });

  it('sends only what an edit changed, and keeps a colour of its own', async () => {
    const api = fakeApi({ tags: [aTag('Cosy', { color: '#123456' }), aTag('Grim')] });
    const { user } = tags();
    await user.click(await button('Edit Cosy'));
    const dialog = await inDialog();
    expect(dialog.getByLabelText('Other colour')).toHaveValue('#123456');
    await user.clear(dialog.getByLabelText('Name'));
    await user.type(dialog.getByLabelText('Name'), 'Grim');
    await user.click(dialog.getByRole('button', { name: 'Save' }));
    expect(await dialog.findByText('A tag with this name already exists.')).toBeInTheDocument();
    await user.clear(dialog.getByLabelText('Name'));
    await user.type(dialog.getByLabelText('Name'), 'Snug');
    await user.click(dialog.getByRole('button', { name: 'Save' }));
    expect(await button('Edit Snug')).toBeInTheDocument();
    expect(api.sent.at(-1)).toEqual({ update: { name: 'Snug' } });
  });

  it('sends a swatch that was picked', async () => {
    const api = fakeApi({ tags: [aTag('Cosy')] });
    const { user } = tags();
    await user.click(await button('Edit Cosy'));
    const dialog = await inDialog();
    expect(dialog.getByRole('radio', { name: 'Sage' })).toBeChecked();
    await user.click(dialog.getByRole('radio', { name: 'Navy' }));
    await user.click(dialog.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(api.sent).toEqual([{ update: { color: '#2f4560' } }]);
    });
  });

  it.each([
    [false, 'No book has this tag.'],
    [true, 'Some books have this tag: it will be removed from them.'],
  ])('asks before deleting, saying whether books have it now (%s)', async (inUse, said) => {
    const api = fakeApi({ tags: [aTag('Cosy', { in_use: !inUse }), aTag('Grim')] });
    const { user } = tags();
    const remove = await button('Delete Cosy');
    // Changed since the list was read.
    api.tags = [aTag('Cosy', { in_use: inUse }), aTag('Grim')];
    await user.click(remove);
    const dialog = within(await screen.findByRole('alertdialog'));
    expect(dialog.getByText(said)).toBeInTheDocument();
    await user.click(dialog.getByRole('button', { name: 'Delete it' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Delete Cosy' })).not.toBeInTheDocument();
    });
    expect(api.sent).toEqual([{ delete: 'cosy' }]);
    // Not lost with the row: the next press of Tab reaches "New tag".
    await user.tab();
    expect(screen.getByRole('button', { name: 'New tag' })).toHaveFocus();
  });
});

describe('Admin Tag Suggestions', () => {
  it('lists who asked, by email without a name, and counts them on the tab', async () => {
    fakeApi({ pending: [aSuggestion('Grimdark', { note: 'For Abercrombie' }), aSuggestion('Cosy', { suggested_by: 'linus' })] });
    suggestions();
    expect(await screen.findByText(/^Asked by Grace · /)).toBeInTheDocument();
    expect(screen.getByText(/^Asked by linus@example.com · /)).toBeInTheDocument();
    expect(screen.getByText('For Abercrombie')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Suggestions, 2 waiting' })).toBeInTheDocument();
  });

  it('keeps the list when who asked cannot be read', async () => {
    const api = fakeApi({ pending: [aSuggestion('Grimdark')] });
    api.areNamesDown = true;
    const { user } = suggestions();
    expect(await screen.findByText('Couldn’t load who asked.')).toBeInTheDocument();
    expect(screen.getByText('Grimdark')).toBeInTheDocument();
    api.areNamesDown = false;
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByText(/^Asked by Grace · /)).toBeInTheDocument();
  });

  it('rejects in one press, and the count goes with it', async () => {
    const api = fakeApi({ pending: [aSuggestion('Grimdark')] });
    const { user } = suggestions();
    await user.click(await button('Reject Grimdark'));
    expect(await screen.findByText('No suggestion is waiting.')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Suggestions' })).toBeInTheDocument();
    expect(api.sent).toEqual([{ reject: 'grimdark' }]);
  });

  it('accepts under a corrected name, saying first that one is taken', async () => {
    const api = fakeApi({ tags: [aTag('Grim')], pending: [aSuggestion('grim')] });
    const { user } = suggestions();
    await user.click(await button('Accept grim'));
    const dialog = await inDialog();
    expect(dialog.getByLabelText('Name')).toHaveValue('grim');
    await user.click(dialog.getByRole('button', { name: 'Accept' }));
    expect(await dialog.findByText(/Change the name, or close this and reject/)).toBeInTheDocument();
    await user.type(dialog.getByLabelText('Name'), 'dark');
    await user.click(dialog.getByRole('button', { name: 'Accept' }));
    expect(await screen.findByText('No suggestion is waiting.')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(api.sent.at(-1)).toEqual({ accept: { name: 'grimdark', color: '#a04d35', is_spoiler: false, is_mood: false } });
  });

  it('leaves the next dialog open when an earlier accept answers late', async () => {
    const api = fakeApi({ pending: [aSuggestion('Grimdark'), aSuggestion('Cosy')] });
    const hold = aHold();
    api.acceptHold = hold.released;
    const { user } = suggestions();
    await user.click(await button('Accept Grimdark'));
    const first = await inDialog();
    await user.click(first.getByRole('button', { name: 'Accept' }));
    await user.keyboard('{Escape}');
    await user.click(await button('Accept Cosy'));
    const second = await inDialog();
    await user.type(second.getByLabelText('Name'), ' nights');
    hold.release();
    await waitFor(() => {
      expect(screen.queryByText('Grimdark')).not.toBeInTheDocument();
    });
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(second.getByLabelText('Name')).toHaveValue('Cosy nights');
  });

  it.each(['Accept', 'Reject'])('says the other Admin decided it first (%s)', async (choice) => {
    const api = fakeApi({ pending: [aSuggestion('Grimdark')] });
    api.isDecidedElsewhere = true;
    const { user } = suggestions();
    await user.click(await button(`${choice} Grimdark`));
    if (choice === 'Accept') {
      const dialog = await inDialog();
      await user.click(dialog.getByRole('button', { name: 'Accept' }));
    }
    expect(await screen.findByText('Grimdark has already been decided.')).toBeInTheDocument();
    expect(await screen.findByText('No suggestion is waiting.')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
});
