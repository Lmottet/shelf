import { screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getGetEditionHoldersUrl, getLookupIsbnUrl } from '@shelf/contract';
import type { Edition, EditionHolders, LookupResult, Ownership } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { fakeBarcodeReader } from '@/test/barcode-reader';
import { anItem, fakeLibrary } from '@/test/library';
import { stubPointer } from '@/test/pointer';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const ISBN = '9780441478125';
const TITLE = 'The Left Hand of Darkness';

const edition: Edition = { ...anItem(TITLE).edition, isbn13: ISBN };

const nobody: EditionHolders = { owners: [], others: [], same_tome: [] };

const owner = (name: string | null, isLent = false) => ({
  item_id: `${name}-item`,
  library_id: `${name}-library`,
  lent: isLent,
  user: { id: `${name}-id`, display_name: name },
});

const otherEdition = (...owners: ReturnType<typeof owner>[]) => ({ edition: anItem(TITLE).edition, owners, others: [] });

/** Scans the book on a phone, the holders read answering with `answer`. Returns the card. */
async function scanned(answer: () => Response | Promise<Response>, ownership?: Ownership) {
  stubPointer('coarse');
  fakeLibrary(...(ownership ? [{ ...anItem(TITLE, { ownership }), edition }] : []));
  const lookupUrl = apiUrl(getLookupIsbnUrl());
  const holdersUrl = apiUrl(getGetEditionHoldersUrl(edition.id));
  const lookup: LookupResult = { status: 'found', edition, source: 'manual' };
  server.use(
    http.post(lookupUrl, () => HttpResponse.json(lookup)),
    http.get(holdersUrl, answer),
  );
  const phone = fakeBarcodeReader();
  const app = renderApp('/library/add', { languages: ['en'], barcodeReader: phone.reader });
  await phone.open(app.user);
  phone.read(ISBN);
  const card = await screen.findByRole('dialog', { name: 'Scan a book' });
  await within(card).findByRole('heading', { name: TITLE });
  return { ...app, camera: phone.camera, card };
}

const holding = (holders: Partial<EditionHolders>) => scanned(() => HttpResponse.json({ ...nobody, ...holders }));

describe('the scan card saying who has the book', () => {
  it.each([
    ['owned', 'You already have it.'],
    ['borrowed', 'You borrowed it.'],
    ['wishlist', 'It’s on your Wishlist.'],
  ] as const)('says the book is %s', async (ownership, said) => {
    const { card } = await scanned(() => HttpResponse.json(nobody), ownership);
    expect(await within(card).findByText(said)).toBeInTheDocument();
  });

  it('says you don’t have it', async () => {
    const { card } = await holding({});
    expect(await within(card).findByText('You don’t have it.')).toBeInTheDocument();
  });

  it('says you have it even when who else has it can’t be read', async () => {
    const { card } = await scanned(() => problemResponse(aProblem(403, 'forbidden')), 'owned');
    expect(await within(card).findByText('You already have it.')).toBeInTheDocument();
    expect(await within(card).findByRole('button', { name: 'Try again' })).toBeInTheDocument();
  });

  it('names those who own it, and whose copy is lent', async () => {
    const { card } = await holding({ owners: [owner('Marc'), owner('Zoé', true), owner(null)] });
    const owners = within(await within(card).findByRole('list', { name: 'Owned by' })).getAllByRole('listitem');
    expect(owners.map((item) => item.textContent)).toEqual(['Marc', 'ZoéLent', 'A member']);
  });

  it('leaves out those who only borrowed or wish for it', async () => {
    const { card } = await holding({ others: [{ item_id: 'i', library_id: 'l', ownership: 'wishlist', user: { id: 'u', display_name: 'Marc' } }] });
    expect(await within(card).findByText('You don’t have it.')).toBeInTheDocument();
    expect(within(card).queryByText(/Marc/)).not.toBeInTheDocument();
  });

  it('says that a member has another edition when nobody has this one', async () => {
    const { card } = await holding({ same_tome: [otherEdition(owner('Marc')), otherEdition()] });
    expect(await within(card).findByText('Marc has another edition.')).toBeInTheDocument();
  });

  it('names each of them once', async () => {
    const { card } = await holding({ same_tome: [otherEdition(owner('Marc'), owner('Zoé')), otherEdition(owner('Marc'))] });
    expect(await within(card).findByText('Marc and Zoé have another edition.')).toBeInTheDocument();
  });

  it('says nothing of other editions when somebody owns this one', async () => {
    const { card } = await holding({ owners: [owner('Zoé')], same_tome: [otherEdition(owner('Marc'))] });
    await within(card).findByText('Zoé');
    expect(within(card).queryByText(/another edition/)).not.toBeInTheDocument();
  });

  it('lets Done be pressed while it is loading', async () => {
    const answer = Promise.withResolvers<Response>();
    const { card, user, camera } = await scanned(() => answer.promise);
    expect(within(card).getAllByText('Loading…')).not.toHaveLength(0);
    await user.click(within(card).getByRole('button', { name: 'Done' }));
    expect(camera.isOn).toBe(false);
    answer.resolve(HttpResponse.json(nobody));
  });

  it('says a book that is gone can’t be found, and keeps Done', async () => {
    const { card } = await scanned(() => problemResponse(aProblem(404, 'not_found')));
    expect(await within(card).findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
    expect(within(card).getByRole('button', { name: 'Done' })).toBeEnabled();
  });

  it('says it could not be read, tries again, and keeps Done', async () => {
    let isDown = true;
    const { card, user, camera } = await scanned(() => (isDown ? problemResponse(aProblem(403, 'forbidden')) : HttpResponse.json(nobody)));
    const retry = await within(card).findByRole('button', { name: 'Try again' });
    expect(within(card).getByRole('button', { name: 'Done' })).toBeEnabled();
    isDown = false;
    await user.click(retry);
    expect(await within(card).findByText('You don’t have it.')).toBeInTheDocument();
    await user.click(within(card).getByRole('button', { name: 'Done' }));
    expect(camera.isOn).toBe(false);
  });
});
