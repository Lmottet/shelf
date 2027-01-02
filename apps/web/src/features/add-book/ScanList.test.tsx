import { act, screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  getAddBorrowedItemUrl,
  getAddLibraryItemUrl,
  getConfirmLookupUrl,
  getCreateEditionUrl,
  getGetEditionHoldersUrl,
  getListBorrowedLoansUrl,
  getLookupIsbnUrl,
  getSearchEditionsUrl,
  getStartLoanUrl,
  getUpdateLibraryItemUrl,
} from '@shelf/contract';
import type { Edition, Loan, LookupResult, Ownership, OwnLibraryItem } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { fakeBarcodeReader } from '@/test/barcode-reader';
import { anItem, fakeLibrary } from '@/test/library';
import { stubPointer } from '@/test/pointer';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const urlLookupIsbn = apiUrl(getLookupIsbnUrl());
const urlAddLibraryItem = apiUrl(getAddLibraryItemUrl());
const urlUpdateLibraryItem = apiUrl(getUpdateLibraryItemUrl(':id'));
const urlListBorrowedLoans = apiUrl(getListBorrowedLoansUrl());
const urlAddBorrowedItem = apiUrl(getAddBorrowedItemUrl(':id'));
const urlConfirmLookup = apiUrl(getConfirmLookupUrl());
const urlCreateEdition = apiUrl(getCreateEditionUrl());
const urlSearchEditions = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));

const DARKNESS = '9780441478125';
const PIRANESI = '9780306406157';
const EMMA = '9783161484100';
const DUNE = '9780441013593';
const titles: Record<string, string> = { [DARKNESS]: 'The Left Hand of Darkness', [PIRANESI]: 'Piranesi', [EMMA]: 'Emma', [DUNE]: 'Dune' };
const darkness = titles[DARKNESS] ?? '';
const piranesi = titles[PIRANESI] ?? '';
const emma = titles[EMMA] ?? '';
const dune = titles[DUNE] ?? '';

const anEdition = (isbn: string): Edition => ({
  ...anItem(titles[isbn] ?? isbn, { author: 'An Author' }).edition,
  id: `edition-${isbn}`,
  isbn13: isbn,
});

// The scan card asks who has each book it finds.
const urlHolders = apiUrl(getGetEditionHoldersUrl(':id'));
const nobodyHolds = http.get(urlHolders, () => HttpResponse.json({ owners: [], others: [], same_tome: [] }));

/** Every ISBN is found, after `wait` if there is one; records what was asked. */
function lookups(
  answer: (isbn: string) => LookupResult = (isbn) => ({ status: 'found', edition: anEdition(isbn), source: 'manual' }),
  wait?: Promise<unknown>,
) {
  const asked: string[] = [];
  server.use(
    nobodyHolds,
    http.post(urlLookupIsbn, async ({ request }) => {
      const { isbn } = (await request.json()) as { isbn: string };
      asked.push(isbn);
      await wait;
      return HttpResponse.json(answer(isbn));
    }),
  );
  return asked;
}

const anItemOf = (isbn: string, ownership: Ownership): OwnLibraryItem => ({
  ...anItem(titles[isbn] ?? isbn, { ownership }),
  edition: anEdition(isbn),
});

/** A Loan a member recorded to you, not in your Library yet. */
const aLoanOf = (isbn: string, name: string | null): Loan => ({
  id: `loan-${isbn}`,
  edition: anEdition(isbn),
  way: 'borrowed',
  is_own: false,
  other: { kind: 'user', id: 'u2', display_name: name },
});

const urlStartLoan = apiUrl(getStartLoanUrl(':id'));

/** Adds and changes of ownership on the held library; `refused` answers an add with that problem instead. */
function writes(
  held: { items: OwnLibraryItem[] },
  refused: (edition: string) => ReturnType<typeof aProblem> | undefined = () => undefined,
  loans: Loan[] = [],
) {
  const sent: string[] = [];
  server.use(
    http.get(urlListBorrowedLoans, () => HttpResponse.json(loans)),
    http.post(urlStartLoan, async ({ request }) => {
      const { name } = (await request.json()) as { name: string };
      sent.push(`lent by ${name}`);
      return HttpResponse.json({}, { status: 201 });
    }),
    http.post(urlAddBorrowedItem, ({ params }) => {
      sent.push(`take ${String(params['id'])}`);
      const loan = loans.find((other) => other.id === params['id']);
      if (!loan) return new HttpResponse(null, { status: 404 });
      const isbn = loan.edition.id.replace('edition-', '');
      const before = held.items.find((other) => other.edition.id === loan.edition.id);
      const item: OwnLibraryItem = { ...(before ?? anItemOf(isbn, 'borrowed')), ownership: 'borrowed' };
      held.items = [...held.items.filter((other) => other.id !== item.id), item];
      loan.library_item_id = item.id;
      return HttpResponse.json(item, { status: 201 });
    }),
    http.post(urlAddLibraryItem, async ({ request }) => {
      const body = (await request.json()) as { edition_id: string; ownership: Ownership };
      sent.push(`add ${body.ownership} ${body.edition_id}`);
      const problem = refused(body.edition_id);
      if (problem) return problemResponse(problem);
      const isbn = body.edition_id.replace('edition-', '');
      const item = anItemOf(isbn, body.ownership);
      held.items = [...held.items, item];
      return HttpResponse.json(item, { status: 201 });
    }),
    http.patch(urlUpdateLibraryItem, async ({ request, params }) => {
      const body = (await request.json()) as { ownership: Ownership };
      sent.push(`change ${body.ownership} ${String(params['id'])}`);
      const before = held.items.find((other) => other.id === params['id']);
      if (!before) return new HttpResponse(null, { status: 404 });
      const item = { ...before, ...body };
      held.items = held.items.map((other) => (other.id === item.id ? item : other));
      return HttpResponse.json(item);
    }),
  );
  return sent;
}

/** The add page on a phone, with a camera the test drives. */
function onAPhone(...items: OwnLibraryItem[]) {
  return arriveOnAPhone('/library/add', ...items);
}

function arriveOnAPhone(path: string, ...items: OwnLibraryItem[]) {
  stubPointer('coarse');
  const held = fakeLibrary(...items);
  const phone = fakeBarcodeReader();
  return { held, ...phone, ...renderApp(path, { languages: ['en'], barcodeReader: phone.reader }) };
}

const press = (name: string) => screen.findByRole('button', { name });
/** Clears the list, and says yes when asked. */
const clear = async (user: ReturnType<typeof onAPhone>['user']) => {
  await user.click(await press('Clear the list'));
  await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Clear' }));
};
/** Answers "Who from?" with someone outside the group. */
async function lend(user: ReturnType<typeof onAPhone>['user']) {
  const form = await screen.findByRole('form', { name: 'Who from?' });
  await user.selectOptions(within(form).getByLabelText('Lent by'), 'Someone else');
  await user.type(within(form).getByRole('textbox', { name: 'Their name' }), 'Ana');
  await user.click(within(form).getByRole('button', { name: 'Save' }));
  // The dialog hides the page from queries while it saves: wait for it to be done with this book.
  await vi.waitFor(() => {
    expect(form).not.toBeInTheDocument();
  });
}
const list = () => screen.findByRole('region', { name: 'Scanned books' });
const choice = (name = 'Add them as') => screen.findByRole('combobox', { name });
const choiceFor = (title: string) => choice(`Add ${title} as`);
const gone = () =>
  vi.waitFor(() => {
    expect(screen.queryByRole('region', { name: 'Scanned books' })).not.toBeInTheDocument();
  });
const entry = async (title: string) => {
  const found = await within(await list()).findByRole('heading', { name: title });
  const row = found.closest('li');
  if (!row) throw new Error(`${title} is not in a list`);
  return within(row);
};

/** Scans each in turn and closes on the list. */
async function scanAll(phone: ReturnType<typeof onAPhone>, ...isbns: string[]) {
  await phone.open(phone.user);
  for (const [index, isbn] of isbns.entries()) {
    phone.read(isbn);
    await phone.user.click(await press(index === isbns.length - 1 ? 'Done' : 'Scan more'));
  }
}

describe('scanning a pile', () => {
  it('does not offer to borrow an audiobook, even when the pile is borrowed', async () => {
    lookups((isbn) => ({ status: 'found', edition: { ...anEdition(isbn), format: 'audio' }, source: 'manual' }));
    const phone = onAPhone();
    const sent = writes(phone.held);

    await scanAll(phone, DUNE);
    await phone.user.selectOptions(await choice(), 'Borrowed');

    const row = await choiceFor(dune);
    expect(row).toHaveValue('owned');
    expect(within(row).queryByRole('option', { name: 'Borrowed' })).not.toBeInTheDocument();
    await phone.user.click(await press('Add to my library'));
    await gone();
    expect(sent).toEqual([`add owned edition-${DUNE}`]);
  });

  it('keeps each book in the list: Scan more restarts the camera, Done closes on the list', async () => {
    const asked = lookups();
    const phone = onAPhone();

    await phone.open(phone.user);
    phone.read(DARKNESS);
    await phone.user.click(await press('Scan more'));

    expect(phone.camera.isOn).toBe(true);
    expect(phone.camera.isPaused).toBe(false);
    expect(screen.queryByRole('button', { name: 'Done' })).not.toBeInTheDocument();

    phone.read(PIRANESI);
    await phone.user.click(await press('Done'));

    expect(phone.camera.isOn).toBe(false);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(await entry(darkness)).toBeDefined();
    expect(await entry(piranesi)).toBeDefined();
    expect(asked).toEqual([DARKNESS, PIRANESI]);
  });

  it('goes on during a slow lookup, asked once', async () => {
    const answer = Promise.withResolvers<null>();
    const asked = lookups(undefined, answer.promise);
    const phone = onAPhone();

    await phone.open(phone.user);
    phone.read(DARKNESS);
    await phone.user.click(await press('Scan more'));
    await phone.user.click(await press('Close'));
    answer.resolve(null);

    expect(await entry(darkness)).toBeDefined();
    expect(asked).toEqual([DARKNESS]);
  });

  it('takes Done before the book has arrived', async () => {
    const answer = Promise.withResolvers<null>();
    const asked = lookups(undefined, answer.promise);
    const phone = onAPhone();

    await scanAll(phone, DARKNESS);
    expect(phone.camera.isOn).toBe(false);
    answer.resolve(null);

    expect(await entry(darkness)).toBeDefined();
    expect(asked).toEqual([DARKNESS]);
  });

  it('keeps the book when the scanner is closed on its card', async () => {
    lookups();
    const phone = onAPhone();

    await phone.open(phone.user);
    phone.read(DARKNESS);
    await phone.user.click(await press('Close'));

    expect(await entry(darkness)).toBeDefined();
  });

  it('does not read the same book again while it stays in sight', async () => {
    lookups();
    const phone = onAPhone();

    await phone.open(phone.user);
    phone.read(DARKNESS);
    await phone.user.click(await press('Scan more'));
    phone.read(DARKNESS);

    expect(phone.camera.isPaused).toBe(false);
  });

  it('highlights a book scanned again, never listing it twice', async () => {
    const asked = lookups();
    const phone = onAPhone();

    await phone.open(phone.user);
    phone.read(DARKNESS);
    await phone.user.click(await press('Scan more'));
    phone.read(PIRANESI);
    await phone.user.click(await press('Scan more'));
    phone.read(DARKNESS);
    expect(await screen.findByText('Already in your scanned books.')).toBeInTheDocument();
    await phone.user.click(await press('Done'));

    expect(within(await list()).getAllByRole('listitem')).toHaveLength(2);
    const scannedAgain = await within(await list()).findByRole('heading', { name: darkness });
    expect(scannedAgain.closest('li')).toHaveAttribute('aria-current', 'true');
    expect(asked).toEqual([DARKNESS, PIRANESI]);
  });
});

describe('adding the scanned books', () => {
  it('says beforehand what one press will do, then does it', async () => {
    lookups();
    const wished = anItemOf(PIRANESI, 'wishlist');
    const borrowed = anItemOf(DUNE, 'borrowed');
    const phone = onAPhone(wished, anItemOf(EMMA, 'owned'), borrowed);
    const sent = writes(phone.held);

    await scanAll(phone, DARKNESS, PIRANESI, EMMA, DUNE);
    const [first, second, third] = [await entry(darkness), await entry(piranesi), await entry(emma)];
    expect(await first.findByText('Will be added as owned.')).toBeInTheDocument();
    expect(await second.findByText('On your wishlist: will become owned.')).toBeInTheDocument();
    expect(await third.findByText('You already have it: nothing to add.')).toBeInTheDocument();
    const fourth = await entry(dune);
    expect(await fourth.findByText('You borrowed it: will become owned.')).toBeInTheDocument();
    expect(sent).toEqual([]);

    await phone.user.click(await press('Add to my library'));

    const added = await screen.findByRole('region', { name: 'Just added' });
    expect(await within(added).findByRole('link', { name: `${darkness}, Owned` })).toBeInTheDocument();
    expect(within(added).getByRole('link', { name: `${piranesi}, Owned` })).toBeInTheDocument();
    expect(within(added).queryByRole('link', { name: `${emma}, Owned` })).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Scanned books' })).not.toBeInTheDocument();
    // Oldest first.
    expect(sent).toEqual([`add owned edition-${DARKNESS}`, `change owned ${wished.id}`, `change owned ${borrowed.id}`]);
  });

  it('keeps only the books that failed, with a retry', async () => {
    lookups();
    const phone = onAPhone();
    let isDown = true;
    const sent = writes(phone.held, (edition) => (isDown && edition === `edition-${PIRANESI}` ? aProblem(503, 'unavailable') : undefined));

    await scanAll(phone, DARKNESS, PIRANESI);
    await phone.user.click(await press('Add to my library'));

    const failed = await entry(piranesi);
    expect(await failed.findByRole('alert')).toBeInTheDocument();
    expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    expect(screen.getByRole('region', { name: 'Just added' })).toHaveTextContent(darkness);

    isDown = false;
    await phone.user.click(failed.getByRole('button', { name: `Try again: ${piranesi}` }));

    await vi.waitFor(() => {
      expect(screen.queryByRole('region', { name: 'Scanned books' })).not.toBeInTheDocument();
    });
    expect(sent.filter((write) => write.includes(DARKNESS))).toHaveLength(1);
  });

  it('counts an add refused as already there as done', async () => {
    lookups();
    const phone = onAPhone();
    writes(phone.held, () => {
      // Added from another device since your books were read.
      phone.held.items = [anItemOf(DARKNESS, 'owned')];
      return aProblem(409, 'conflict');
    });

    await scanAll(phone, DARKNESS);
    await phone.user.click(await press('Add to my library'));

    expect(await screen.findByRole('region', { name: 'Just added' })).toHaveTextContent(darkness);
    expect(screen.queryByRole('region', { name: 'Scanned books' })).not.toBeInTheDocument();
  });

  it('makes a book owned when the add is refused because it is on your wishlist', async () => {
    lookups();
    const phone = onAPhone();
    const wished = anItemOf(DARKNESS, 'wishlist');
    const sent = writes(phone.held, () => {
      phone.held.items = [wished];
      return aProblem(409, 'conflict');
    });

    await scanAll(phone, DARKNESS);
    await phone.user.click(await press('Add to my library'));

    expect(await screen.findByRole('region', { name: 'Just added' })).toHaveTextContent(darkness);
    expect(sent).toEqual([`add owned edition-${DARKNESS}`, `change owned ${wished.id}`]);
  });

  it('forgets what went wrong with a book that leaves the list', async () => {
    lookups();
    const phone = onAPhone();
    writes(phone.held, () => aProblem(503, 'unavailable'));

    await scanAll(phone, DARKNESS, PIRANESI);
    await phone.user.click(await press('Add to my library'));
    const failed = await entry(darkness);
    expect(await failed.findByRole('alert')).toBeInTheDocument();
    await phone.user.click(await press(`Remove ${darkness}`));
    await scanAll(phone, DARKNESS);

    const again = await entry(darkness);
    expect(again.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('leaves a book it could not find, and adds the others', async () => {
    lookups((isbn) => (isbn === PIRANESI ? { status: 'not_found' } : { status: 'found', edition: anEdition(isbn), source: 'manual' }));
    const phone = onAPhone();
    writes(phone.held);

    await scanAll(phone, DARKNESS, PIRANESI);
    expect(await within(await list()).findByText('We don’t know this ISBN yet.')).toBeInTheDocument();
    await phone.user.click(await press('Add to my library'));

    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(await list()).toHaveTextContent(PIRANESI);
  });
});

describe('the saved scan list', () => {
  it('is still there after a reload, for the same account only', async () => {
    lookups();
    const first = onAPhone();
    await scanAll(first, DARKNESS);
    first.unmount();

    const again = onAPhone();
    expect(await entry(darkness)).toBeDefined();
    again.unmount();

    const other = fakeBarcodeReader();
    server.use(meHandler(aMe({ id: 'someone-else', language: 'en' })));
    renderApp('/library/add', { languages: ['en'], barcodeReader: other.reader });
    expect(await screen.findByRole('textbox', { name: 'ISBN' })).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Scanned books' })).not.toBeInTheDocument();
  });

  it('drops one book or all of them, adding nothing', async () => {
    lookups();
    const phone = onAPhone();
    const sent = writes(phone.held);
    await scanAll(phone, DARKNESS, PIRANESI, EMMA);

    await phone.user.click(await press(`Remove ${piranesi}`));
    expect(within(await list()).getAllByRole('listitem')).toHaveLength(2);

    await phone.user.click(await press('Clear the list'));
    const asked = await screen.findByRole('alertdialog', { name: 'Clear the list?' });
    expect(asked).toHaveTextContent('2 scanned books will be removed from the list.');
    await phone.user.click(within(asked).getByRole('button', { name: 'Cancel' }));
    expect(within(await list()).getAllByRole('listitem')).toHaveLength(2);

    await clear(phone.user);
    expect(screen.queryByRole('region', { name: 'Scanned books' })).not.toBeInTheDocument();
    expect(sent).toEqual([]);
  });
});

const added = (how: Ownership) => () => `add ${how} edition-${DARKNESS}`;
const changed = (how: Ownership) => (id: string) => `change ${how} ${id}`;

describe('owned, Wishlist or borrowed', () => {
  it.each([
    [undefined, 'owned', 'Will be added as owned.', added('owned')],
    [undefined, 'wishlist', 'Will be added to your wishlist.', added('wishlist')],
    [undefined, 'borrowed', 'Will be added as borrowed.', added('borrowed')],
    ['wishlist', 'owned', 'On your wishlist: will become owned.', changed('owned')],
    ['wishlist', 'wishlist', 'Already on your wishlist: nothing to add.', undefined],
    ['wishlist', 'borrowed', 'On your wishlist: will become borrowed.', changed('borrowed')],
    ['borrowed', 'owned', 'You borrowed it: will become owned.', changed('owned')],
    ['borrowed', 'wishlist', 'You borrowed it: it stays borrowed.', undefined],
    ['borrowed', 'borrowed', 'You already borrowed it: nothing to add.', undefined],
    ['owned', 'owned', 'You already have it: nothing to add.', undefined],
    ['owned', 'wishlist', 'You own it: it stays owned.', undefined],
    ['owned', 'borrowed', 'You own it: it stays owned.', undefined],
  ] as const)('a book held as %s, chosen as %s: %s', async (held, chosen, said, write) => {
    lookups();
    const item = held ? anItemOf(DARKNESS, held) : undefined;
    const path = chosen === 'owned' ? '/library/add' : `/library/add?as=${chosen}`;
    const phone = arriveOnAPhone(path, ...(item ? [item] : []));
    const sent = writes(phone.held);

    await scanAll(phone, DARKNESS);
    expect(await choice()).toHaveValue(chosen);
    const row = await entry(darkness);
    expect(await row.findByText(said)).toBeInTheDocument();
    await phone.user.click(await press('Add to my library'));
    const isBorrowing = chosen === 'borrowed' && write !== undefined;
    if (isBorrowing) await lend(phone.user);

    await gone();
    expect(sent).toEqual(write ? [write(item?.id ?? ''), ...(isBorrowing ? ['lent by Ana'] : [])] : []);
  });

  it('lets one book differ from the list, whatever the list becomes', async () => {
    lookups();
    const phone = onAPhone();
    const sent = writes(phone.held);
    await scanAll(phone, DARKNESS, PIRANESI);

    await phone.user.selectOptions(await choiceFor(darkness), 'borrowed');
    await phone.user.selectOptions(await choice(), 'wishlist');
    expect(await choiceFor(darkness)).toHaveValue('borrowed');
    expect(await choiceFor(piranesi)).toHaveValue('wishlist');
    await phone.user.click(await press('Add to my library'));
    await lend(phone.user);

    await gone();
    expect(sent).toEqual([`add borrowed edition-${DARKNESS}`, 'lent by Ana', `add wishlist edition-${PIRANESI}`]);
  });

  it('keeps both choices over a reload, over what the address says', async () => {
    lookups();
    const first = arriveOnAPhone('/library/add?as=wishlist');
    await scanAll(first, DARKNESS, PIRANESI);
    await first.user.selectOptions(await choice(), 'owned');
    await first.user.selectOptions(await choiceFor(piranesi), 'borrowed');
    first.unmount();

    arriveOnAPhone('/library/add?as=wishlist');

    expect(await choice()).toHaveValue('owned');
    expect(await choiceFor(darkness)).toHaveValue('owned');
    expect(await choiceFor(piranesi)).toHaveValue('borrowed');
  });

  it('keeps the choice it came with, and starts afresh once the list is empty', async () => {
    lookups();
    const first = arriveOnAPhone('/library/add?as=wishlist');
    await scanAll(first, DARKNESS);
    first.unmount();

    const again = onAPhone();
    expect(await choice()).toHaveValue('wishlist');
    await clear(again.user);
    await scanAll(again, DARKNESS);

    expect(await choice()).toHaveValue('owned');
  });
});

describe('the list’s choice and the page it is shown on', () => {
  it.each([
    ['started plain, then opened for the Wishlist', '/library/add', '/library/add?as=wishlist', 'wishlist'],
    ['started for the Wishlist, then opened to borrow', '/library/add?as=wishlist', '/library/add?as=borrowed', 'borrowed'],
    ['started for the Wishlist, then opened plain', '/library/add?as=wishlist', '/library/add', 'wishlist'],
    ['started plain, then opened plain', '/library/add', '/library/add', 'owned'],
  ])('%s', async (_case, startedOn, shownOn, expected) => {
    lookups();
    const first = arriveOnAPhone(startedOn);
    await scanAll(first, DARKNESS);
    first.unmount();

    arriveOnAPhone(shownOn);

    expect(await choice()).toHaveValue(expected);
    expect(await choiceFor(darkness)).toHaveValue(expected);
  });

  it('is what was picked on the list, whatever the page was opened for', async () => {
    lookups();
    const first = onAPhone();
    await scanAll(first, DARKNESS);
    await first.user.selectOptions(await choice(), 'wishlist');
    first.unmount();

    arriveOnAPhone('/library/add?as=borrowed');

    expect(await choice()).toHaveValue('wishlist');
  });

  it.each([
    ['/library/add', 'owned'],
    ['/library/add?as=wishlist', 'wishlist'],
  ])('is not changed by one book’s own choice taken to the form by hand, from %s', async (path, expected) => {
    lookups((isbn) =>
      isbn === PIRANESI
        ? { status: 'candidate', candidate: { isbn13: isbn, title: piranesi, authors: ['An Author'], format: 'physical', source: 'google' } }
        : { status: 'found', edition: anEdition(isbn), source: 'manual' },
    );
    const phone = arriveOnAPhone(path);
    writes(phone.held);
    server.use(
      http.get(urlSearchEditions, () => HttpResponse.json({ editions: [] })),
      http.post(urlCreateEdition, () => HttpResponse.json(anEdition(PIRANESI), { status: 201 })),
    );
    await scanAll(phone, DARKNESS, PIRANESI);
    await phone.user.selectOptions(await choiceFor(piranesi), 'borrowed');

    await phone.user.click(await within(await list()).findByRole('link', { name: 'Not this book' }));
    await phone.user.type(await screen.findByRole('textbox', { name: 'Title' }), piranesi);
    await phone.user.click(screen.getByRole('button', { name: /borrowed/i }));
    await lend(phone.user);

    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(await choice()).toHaveValue(expected);
  });
});

describe('adding an unknown book by hand, from a list opened for the Wishlist after it was started', () => {
  it('leaves the list on the Wishlist', async () => {
    lookups((isbn) => (isbn === PIRANESI ? { status: 'not_found' } : { status: 'found', edition: anEdition(isbn), source: 'manual' }));
    const first = onAPhone();
    await scanAll(first, DARKNESS, PIRANESI);
    first.unmount();

    const phone = arriveOnAPhone('/library/add?as=wishlist');
    writes(phone.held);
    server.use(
      http.get(urlSearchEditions, () => HttpResponse.json({ editions: [] })),
      http.post(urlCreateEdition, () => HttpResponse.json(anEdition(PIRANESI), { status: 201 })),
    );
    await phone.user.click(await within(await list()).findByRole('link', { name: 'Add it by hand' }));
    await phone.user.type(await screen.findByRole('textbox', { name: 'Title' }), piranesi);
    await phone.user.click(screen.getByRole('button', { name: /wishlist/i }));

    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(await choice()).toHaveValue('wishlist');
  });
});

describe('the page’s choice after adding by hand, with one picked on the list', () => {
  it.each([
    ['/library/add?as=wishlist', 'owned', /^add as owned/i, { as: 'wishlist' }],
    ['/library/add', 'borrowed', /borrowed/i, {}],
  ])('is still the one of %s, with %s picked', async (path, picked, pressed, expected) => {
    lookups(() => ({ status: 'not_found' }));
    const phone = arriveOnAPhone(path);
    writes(phone.held);
    server.use(
      http.get(urlSearchEditions, () => HttpResponse.json({ editions: [] })),
      http.post(urlCreateEdition, () => HttpResponse.json(anEdition(PIRANESI), { status: 201 })),
    );
    await scanAll(phone, PIRANESI);
    await phone.user.selectOptions(await choice(), picked);

    await phone.user.click(await within(await list()).findByRole('link', { name: 'Add it by hand' }));
    await phone.user.type(await screen.findByRole('textbox', { name: 'Title' }), piranesi);
    await phone.user.click(screen.getByRole('button', { name: pressed }));
    if (picked === 'borrowed') await lend(phone.user);

    await gone();
    expect(phone.router.state.location.search).toEqual(expected);
  });
});

describe('a book added by hand with a choice of its own, from a list shown on the Wishlist', () => {
  it('leaves the page, and the books following it, on the Wishlist', async () => {
    lookups((isbn) =>
      isbn === PIRANESI
        ? { status: 'candidate', candidate: { isbn13: isbn, title: piranesi, authors: ['An Author'], format: 'physical', source: 'google' } }
        : { status: 'found', edition: anEdition(isbn), source: 'manual' },
    );
    const first = onAPhone();
    await scanAll(first, DARKNESS, PIRANESI);
    first.unmount();

    const phone = arriveOnAPhone('/library/add?as=wishlist');
    writes(phone.held);
    server.use(
      http.get(urlSearchEditions, () => HttpResponse.json({ editions: [] })),
      http.post(urlCreateEdition, () => HttpResponse.json(anEdition(PIRANESI), { status: 201 })),
    );
    await phone.user.selectOptions(await choiceFor(piranesi), 'borrowed');
    await phone.user.click(await within(await list()).findByRole('link', { name: 'Not this book' }));
    await phone.user.type(await screen.findByRole('textbox', { name: 'Title' }), piranesi);
    await phone.user.click(screen.getByRole('button', { name: /borrowed/i }));
    await lend(phone.user);

    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(phone.router.state.location.search).toEqual({ as: 'wishlist' });
    expect(await choice()).toHaveValue('wishlist');
  });
});

describe('borrowed books', () => {
  it.each([
    ['not in your Library', 'Marc', 'Borrowed from Marc'],
    ['on your wishlist', 'Marc', 'Borrowed from Marc'],
    ['on your wishlist', null, 'Borrowed'],
  ] as const)('takes the recorded Loan of a book %s (lender %s), asking nothing', async (held, name, badge) => {
    lookups();
    const phone = arriveOnAPhone('/library/add?as=borrowed', ...(held === 'on your wishlist' ? [anItemOf(DARKNESS, 'wishlist')] : []));
    const sent = writes(phone.held, undefined, [aLoanOf(DARKNESS, name)]);

    await scanAll(phone, DARKNESS);
    await phone.user.click(await press('Add to my library'));

    const added = await screen.findByRole('region', { name: 'Just added' });
    expect(within(added).getByText(badge)).toBeInTheDocument();
    expect(sent).toEqual([`take loan-${DARKNESS}`]);
    expect(screen.queryByRole('form', { name: /Who lent it/ })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Who lent it/ })).not.toBeInTheDocument();
  });

  it('asks from whom before adding, and keeps a book whose question was closed', async () => {
    lookups();
    const wished = anItemOf(PIRANESI, 'wishlist');
    const phone = arriveOnAPhone('/library/add?as=borrowed', wished);
    const sent = writes(phone.held);

    await scanAll(phone, DARKNESS, PIRANESI);
    const row = await entry(darkness);
    expect(await row.findByText('Will be added as borrowed.')).toBeInTheDocument();
    expect(screen.queryByRole('form', { name: 'Who from?' })).not.toBeInTheDocument();
    await phone.user.click(await press('Add to my library'));

    // Nothing is written before the answer.
    await screen.findByRole('form', { name: 'Who from?' });
    expect(sent).toEqual([]);
    await lend(phone.user);
    await vi.waitFor(() => {
      expect(screen.getByRole('dialog')).toHaveTextContent(piranesi);
    });
    await phone.user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Cancel' }));

    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(await entry(piranesi)).toBeDefined();
    expect(sent).toEqual([`add borrowed edition-${DARKNESS}`, 'lent by Ana']);
  });

  it('borrows a book found to be on your wishlist when the add is refused', async () => {
    lookups();
    const phone = arriveOnAPhone('/library/add?as=borrowed');
    const wished = anItemOf(DARKNESS, 'wishlist');
    const sent = writes(phone.held, () => {
      phone.held.items = [wished];
      return aProblem(409, 'conflict');
    });

    await scanAll(phone, DARKNESS);
    await phone.user.click(await press('Add to my library'));
    await lend(phone.user);

    await gone();
    expect(sent).toEqual([`add borrowed edition-${DARKNESS}`, `change borrowed ${wished.id}`, 'lent by Ana']);
  });
});

/** Darkness is known to Google Books only, the others are found; records what was confirmed. */
function onlyGoogleKnows() {
  const confirmed: string[] = [];
  lookups((isbn) =>
    isbn === DARKNESS
      ? { status: 'candidate', candidate: { isbn13: isbn, title: darkness, authors: ['An Author'], format: 'physical', source: 'google' } }
      : { status: 'found', edition: anEdition(isbn), source: 'manual' },
  );
  server.use(
    http.post(urlConfirmLookup, async ({ request }) => {
      const { isbn } = (await request.json()) as { isbn: string };
      confirmed.push(isbn);
      return HttpResponse.json(anEdition(isbn));
    }),
  );
  return confirmed;
}

describe('a book only Google Books knows', () => {
  it('waits for its own press, then is confirmed and added as chosen', async () => {
    const confirmed = onlyGoogleKnows();
    const phone = onAPhone();
    const sent = writes(phone.held);
    await scanAll(phone, DARKNESS, PIRANESI);
    await phone.user.selectOptions(await choiceFor(darkness), 'wishlist');

    await phone.user.click(await press('Add to my library'));
    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(confirmed).toEqual([]);

    await phone.user.click(await press(`Confirm and add: ${darkness}`));

    await gone();
    expect(confirmed).toEqual([DARKNESS]);
    expect(sent).toEqual([`add owned edition-${PIRANESI}`, `add wishlist edition-${DARKNESS}`]);
  });

  it('stays, to be tried again, when it could not be saved', async () => {
    onlyGoogleKnows();
    const phone = onAPhone();
    writes(phone.held);
    server.use(http.post(urlConfirmLookup, () => problemResponse(aProblem(503, 'unavailable')), { once: true }));
    await scanAll(phone, DARKNESS);
    const row = await entry(darkness);

    await phone.user.click(await row.findByRole('button', { name: `Confirm and add: ${darkness}` }));
    expect(await row.findByRole('alert')).toBeInTheDocument();
    await phone.user.click(row.getByRole('button', { name: `Confirm and add: ${darkness}` }));

    await gone();
  });
});

describe('a book nobody knows', () => {
  it('leads to adding by hand, and leaves the list once added, the others kept', async () => {
    const asked = lookups((isbn) => (isbn === PIRANESI ? { status: 'not_found' } : { status: 'found', edition: anEdition(isbn), source: 'manual' }));
    const phone = onAPhone();
    const sent = writes(phone.held);
    server.use(
      http.get(urlSearchEditions, () => HttpResponse.json({ editions: [] })),
      http.post(urlCreateEdition, () => HttpResponse.json(anEdition(PIRANESI), { status: 201 })),
    );
    await scanAll(phone, DARKNESS, PIRANESI);
    await phone.user.selectOptions(await choice(), 'wishlist');

    await phone.user.click(await within(await list()).findByRole('link', { name: 'Add it by hand' }));
    expect(await screen.findByRole('textbox', { name: 'ISBN, if you know it' })).toHaveValue(PIRANESI);
    // Enter takes the list's choice.
    await phone.user.type(screen.getByRole('textbox', { name: 'Title' }), piranesi);
    await phone.user.keyboard('{Enter}');

    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });
    expect(sent).toEqual([`add wishlist edition-${PIRANESI}`]);
    expect(await entry(darkness)).toBeDefined();
    expect(await screen.findByRole('region', { name: 'Just added' })).toHaveTextContent(piranesi);
    expect(asked.filter((isbn) => isbn === DARKNESS)).toHaveLength(1);
  });
});

describe('a book that couldn’t be checked', () => {
  it('shows the retry under way, with nothing to press twice', async () => {
    const answer = Promise.withResolvers<null>();
    let asked = 0;
    lookups();
    server.use(
      http.post(urlLookupIsbn, async () => {
        asked += 1;
        if (asked > 1) await answer.promise;
        return HttpResponse.json({ status: 'unavailable' });
      }),
    );
    const phone = onAPhone();
    await scanAll(phone, DARKNESS);

    await phone.user.click(await press(`Try again: ${DARKNESS}`));

    await vi.waitFor(() => {
      expect(screen.queryByRole('button', { name: `Try again: ${DARKNESS}` })).not.toBeInTheDocument();
    });
    answer.resolve(null);
    expect(await press(`Try again: ${DARKNESS}`)).toBeInTheDocument();
    expect(asked).toBe(2);
  });

  it.each([
    ['the providers are down', () => HttpResponse.json({ status: 'unavailable' })],
    ['the request fails', () => problemResponse(aProblem(500, 'internal'))],
  ])('offers a retry when %s, and holds back no other', async (_why, answer) => {
    lookups();
    let isDown = true;
    server.use(
      http.post(urlLookupIsbn, async ({ request }) => {
        const { isbn } = (await request.clone().json()) as { isbn: string };
        return isDown && isbn === PIRANESI ? answer() : undefined;
      }),
    );
    const phone = onAPhone();
    writes(phone.held);
    await scanAll(phone, DARKNESS, PIRANESI);
    await press(`Try again: ${PIRANESI}`);
    expect(await choiceFor(PIRANESI)).toHaveValue('owned');
    await phone.user.click(await press('Add to my library'));
    await vi.waitFor(async () => {
      expect(within(await list()).getAllByRole('listitem')).toHaveLength(1);
    });

    isDown = false;
    await phone.user.click(await press(`Try again: ${PIRANESI}`));

    expect(await entry(piranesi)).toBeDefined();
  });
});

/** The browser losing or finding its signal. */
function signal(isOnline: boolean) {
  vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(isOnline);
  act(() => {
    dispatchEvent(new Event(isOnline ? 'online' : 'offline'));
  });
}

const waiting = 'No signal: it will be looked up when it returns.';

describe('without signal', () => {
  afterEach(() => {
    signal(true);
  });

  it('keeps the scan waiting, and looks it up when the signal returns', async () => {
    const asked = lookups();
    const phone = onAPhone();
    await press('Scan');
    signal(false);

    await scanAll(phone, DARKNESS);
    expect(await within(await list()).findByText(waiting)).toBeInTheDocument();
    expect(asked).toEqual([]);
    // How it is to be had can be chosen already.
    expect(await choiceFor(DARKNESS)).toHaveValue('owned');

    signal(true);
    expect(await entry(darkness)).toBeDefined();
  });

  it('says that a press is waiting, and adds once the signal returns', async () => {
    lookups();
    const phone = onAPhone();
    const sent = writes(phone.held);
    await scanAll(phone, DARKNESS);
    await entry(darkness);
    const added = 'No signal: adding will finish when it returns.';
    signal(false);
    expect(screen.queryByText(added)).not.toBeInTheDocument();

    await phone.user.click(await press('Add to my library'));
    expect(await within(await list()).findByText(added)).toBeInTheDocument();
    expect(sent).toEqual([]);

    signal(true);
    await gone();
    expect(sent).toEqual([`add owned edition-${DARKNESS}`]);
  });

  it('waits too when the list is reloaded with no signal', async () => {
    const asked = lookups();
    const first = onAPhone();
    await scanAll(first, DARKNESS);
    await entry(darkness);
    first.unmount();
    asked.length = 0;
    // The browser says it has no signal, without having announced it to this page.
    vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(false);

    onAPhone();
    expect(await within(await list()).findByText(waiting)).toBeInTheDocument();
    expect(asked).toEqual([]);

    signal(true);
    expect(await entry(darkness)).toBeDefined();
  });

  it('looks up again a request that was lost, once the signal returns', async () => {
    lookups();
    server.use(http.post(urlLookupIsbn, () => HttpResponse.error(), { once: true }));
    const phone = onAPhone();
    await scanAll(phone, DARKNESS);
    await press(`Try again: ${DARKNESS}`);

    signal(false);
    signal(true);

    expect(await entry(darkness)).toBeDefined();
  });
});

describe('too many lookups', () => {
  it('waits as long as asked, one book at a time, showing no error', async () => {
    const sent: { isbn: string; at: number }[] = [];
    lookups();
    server.use(
      http.post(urlLookupIsbn, async ({ request }) => {
        const { isbn } = (await request.clone().json()) as { isbn: string };
        const isFirst = sent.every((other) => other.isbn !== isbn);
        sent.push({ isbn, at: performance.now() });
        if (!isFirst || isbn === DARKNESS) return undefined;
        const response = problemResponse(aProblem(429, 'rate_limited'));
        response.headers.set('retry-after', '1');
        return response;
      }),
    );
    const phone = onAPhone();

    await scanAll(phone, DARKNESS, PIRANESI, EMMA);

    for (const title of [piranesi, emma]) {
      expect(await within(await list()).findByRole('heading', { name: title }, { timeout: 4000 })).toBeInTheDocument();
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    }
    const [first, second] = sent.slice(3);
    expect((second?.at ?? 0) - (first?.at ?? 0)).toBeGreaterThan(900);
  }, 10_000);
});

describe('scanning a book whose typed lookup is refused for being too many', () => {
  it('waits its turn all the same', async () => {
    const typed = Promise.withResolvers<undefined>();
    let asked = 0;
    lookups();
    server.use(
      http.post(urlLookupIsbn, async () => {
        asked += 1;
        if (asked > 1) return undefined;
        await typed.promise;
        const response = problemResponse(aProblem(429, 'rate_limited'));
        response.headers.set('retry-after', '1');
        return response;
      }),
    );
    const phone = onAPhone();

    await phone.user.type(await screen.findByRole('textbox', { name: 'ISBN' }), PIRANESI);
    // Scanned while the typed lookup is still on its way.
    await scanAll(phone, PIRANESI);
    typed.resolve(undefined);

    expect(await within(await list()).findByRole('heading', { name: piranesi }, { timeout: 4000 })).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  }, 10_000);
});

/** A valid ISBN-13 for each number. */
const isbnOf = (number: number) => {
  const stem = `978${String(number).padStart(9, '0')}`;
  const sum = Array.from(stem, Number).reduce((total, digit, index) => total + digit * (index % 2 === 0 ? 1 : 3), 0);
  return `${stem}${(10 - (sum % 10)) % 10}`;
};

describe('a long saved list reloaded', () => {
  it('looks every book up past the limit, showing no error and holding back none', async () => {
    const isbns = Array.from({ length: 33 }, (_, index) => isbnOf(index));
    localStorage.setItem(`shelf.scans.${aMe().id}`, JSON.stringify({ books: isbns.map((isbn) => ({ isbn })) }));
    lookups();
    // Thirty at once, then one more a second.
    const started = performance.now();
    let allowed = 0;
    server.use(
      http.post(urlLookupIsbn, () => {
        if (allowed < 30 + Math.floor((performance.now() - started) / 1000)) {
          allowed += 1;
          return undefined;
        }
        const response = problemResponse(aProblem(429, 'rate_limited'));
        response.headers.set('retry-after', '1');
        return response;
      }),
    );
    onAPhone();

    const scanned = within(await list());
    await vi.waitFor(async () => {
      expect(await press('Add to my library')).toBeEnabled();
    });
    const found = () => scanned.queryAllByText('Will be added as owned.');
    expect(found().length).toBeLessThan(33);
    await vi.waitFor(
      () => {
        expect(found()).toHaveLength(33);
      },
      { timeout: 10_000 },
    );
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  }, 20_000);
});
