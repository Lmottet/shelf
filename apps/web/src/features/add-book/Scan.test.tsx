import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getGetEditionHoldersUrl, getLookupIsbnUrl } from '@shelf/contract';
import type { Edition, LookupResult } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { fakeBarcodeReader } from '@/test/barcode-reader';
import { anItem, fakeLibrary } from '@/test/library';
import { stubPointer } from '@/test/pointer';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const urlLookupIsbn = apiUrl(getLookupIsbnUrl());
const ISBN = '9780441478125';
const TITLE = 'The Left Hand of Darkness';

const anEdition = (): Edition => ({
  ...anItem(TITLE, { author: 'Ursula K. Le Guin' }).edition,
  isbn13: ISBN,
  publication_year: 1969,
  language: 'en',
  series: [{ series_id: 'series-1', name: 'Hainish Cycle', position: 4 }],
});

const found = (): LookupResult => ({ status: 'found', edition: anEdition(), source: 'manual' });

const nobodyHolds = (editionId: string) =>
  http.get(apiUrl(getGetEditionHoldersUrl(editionId)), () => HttpResponse.json({ owners: [], others: [], same_tome: [] }));

/** The lookup answers this, and records what it was asked. */
function lookupAnswers(result: LookupResult) {
  const asked: unknown[] = [];
  server.use(
    ...(result.status === 'found' ? [nobodyHolds(result.edition.id)] : []),
    http.post(urlLookupIsbn, async ({ request }) => {
      asked.push(await request.json());
      return HttpResponse.json(result);
    }),
  );
  return asked;
}

/** The add page on a phone, with a camera the test drives. */
function onAPhone() {
  stubPointer('coarse');
  fakeLibrary();
  const phone = fakeBarcodeReader();
  return { ...phone, ...renderApp('/library/add', { languages: ['en'], barcodeReader: phone.reader }) };
}

const field = () => screen.getByRole('textbox', { name: 'ISBN' });
const press = (name: string) => screen.findByRole('button', { name });
const scanner = () => screen.findByRole('dialog', { name: 'Scan a book' });
const noScanner = () => {
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
};

describe('scanning a book to add it', () => {
  it('offers no camera with a fine pointer', async () => {
    stubPointer('fine');
    fakeLibrary();
    renderApp('/library/add', { languages: ['en'], barcodeReader: fakeBarcodeReader().reader });
    expect(await screen.findByRole('textbox', { name: 'ISBN' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Scan' })).not.toBeInTheDocument();
  });

  it('pauses on the book, shows it, and Done closes the camera', async () => {
    const asked = lookupAnswers(found());
    const { user, router, camera, read, open } = onAPhone();

    await open(user);
    await scanner();
    expect(camera.isOn).toBe(true);
    read(ISBN);

    expect(camera.isPaused).toBe(true);
    const card = await scanner();
    expect(await within(card).findByRole('heading', { name: TITLE })).toBeInTheDocument();
    expect(within(card).getByText('Ursula K. Le Guin', { selector: 'p' })).toBeInTheDocument();
    expect(within(card).getByText('Hainish Cycle, book 4 · Print · 1969 · English')).toBeInTheDocument();

    await user.click(within(card).getByRole('button', { name: 'Done' }));

    noScanner();
    expect(camera.isOn).toBe(false);
    expect(field()).toHaveValue('');
    expect(router.state.location.href).toBe('/library/add');
    expect(asked).toEqual([{ isbn: ISBN }]);
  });

  it.each([
    ['the providers are down', () => HttpResponse.json({ status: 'unavailable' })],
    ['the request fails', () => problemResponse(aProblem(500, 'internal'))],
  ])('tries again from the card when %s', async (_why, answer) => {
    lookupAnswers(found());
    server.use(http.post(urlLookupIsbn, answer, { once: true }));
    const { user, read, open } = onAPhone();

    await open(user);
    read(ISBN);
    const card = await scanner();
    await user.click(await within(card).findByRole('button', { name: 'Try again' }));

    expect(await within(card).findByRole('heading', { name: TITLE })).toBeInTheDocument();
  });

  it('ignores a barcode that is not an ISBN, and says so', async () => {
    const { user, camera, read, open } = onAPhone();

    await open(user);
    read('4006381333931');

    expect(within(await scanner()).getByRole('status')).toHaveTextContent('That barcode isn’t a book’s ISBN.');
    expect(camera.isPaused).toBe(false);
  });

  it('says on the card that a book is unknown', async () => {
    lookupAnswers({ status: 'not_found' });
    const { user, read, open } = onAPhone();

    await open(user);
    read(ISBN);

    expect(await within(await scanner()).findByText('We don’t know this ISBN yet.')).toBeInTheDocument();
  });

  it('says a refused camera in place, and leaves typing', async () => {
    lookupAnswers(found());
    const { user, fail, open } = onAPhone();

    await open(user);
    fail('refused');

    expect(within(await scanner()).getByRole('alert')).toHaveTextContent('Allow it for this site in your browser’s settings');
    await user.click(await press('Close'));
    noScanner();
    await user.type(field(), ISBN);
    expect(await screen.findByRole('heading', { name: TITLE })).toBeInTheDocument();
  });

  it('says a camera that isn’t available', async () => {
    const { user, fail, open } = onAPhone();
    await open(user);
    fail('unavailable');
    expect(within(await scanner()).getByRole('alert')).toHaveTextContent('The camera isn’t available.');
  });

  it('keeps the book that was read when the camera fails behind its card', async () => {
    lookupAnswers(found());
    const { user, read, fail, open } = onAPhone();

    await open(user);
    read(ISBN);
    fail('unavailable');
    await user.click(await press('Done'));

    noScanner();
    expect(await screen.findByRole('heading', { name: TITLE })).toBeInTheDocument();
  });

  it('opens the camera afresh on Scan more, when it failed behind the card', async () => {
    lookupAnswers(found());
    const { user, camera, read, fail, open } = onAPhone();

    await open(user);
    read(ISBN);
    fail('unavailable');
    await user.click(await press('Scan more'));

    expect(camera.opened).toBe(2);
    expect(camera.isOn).toBe(true);
  });

  it('shows that it is loading until the camera shows its picture', async () => {
    const { user, start, open } = onAPhone();

    await open(user);
    const dialog = await scanner();
    expect(within(dialog).getByText('Loading…')).toBeInTheDocument();
    start();

    expect(within(dialog).queryByText('Loading…')).not.toBeInTheDocument();
  });

  it('says scanning couldn’t load, not that the camera is missing, and tries again', async () => {
    const { user, camera, fail, start, open } = onAPhone();

    await open(user);
    fail('unloaded');

    const alert = within(await scanner()).getByRole('alert');
    expect(alert).toHaveTextContent('Scanning couldn’t load.');
    expect(alert).not.toHaveTextContent('camera');
    await user.click(await press('Try again'));

    expect(camera.opened).toBe(2);
    expect(camera.isOn).toBe(true);
    start();
    expect(within(await scanner()).queryByRole('alert')).not.toBeInTheDocument();
  });

  it('turns the camera off when closed, and keeps what was typed', async () => {
    const { user, camera, open } = onAPhone();
    await user.type(await screen.findByRole('textbox', { name: 'ISBN' }), '978');

    await open(user);
    await user.click(await press('Close'));

    noScanner();
    expect(camera.isOn).toBe(false);
    expect(field()).toHaveValue('978');
  });

  it('turns the camera off when the page is left', async () => {
    const { user, camera, router, open } = onAPhone();
    await open(user);
    expect(camera.isOn).toBe(true);

    await router.navigate({ to: '/library/add/manual' });

    await waitFor(() => {
      expect(camera.isOn).toBe(false);
    });
  });
});
