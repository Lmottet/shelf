import { screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { QuoteWithEdition } from '@shelf/contract';

import { anItem, fakeLibrary } from '@/test/library';
import { aQuoteOf, bookHandlers, quotesHandler } from '@/test/loans';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };

function fakeQuotes(...quotes: QuoteWithEdition[]) {
  fakeLibrary();
  server.use(quotesHandler(quotes));
}

const passages = () => screen.getAllByRole('blockquote').map((quote) => quote.textContent);

describe('Quotes', () => {
  it('shows the passage, the comment, the book and where, spoilers included', async () => {
    const book = anItem('Kindred', { author: 'Octavia Butler' });
    fakeQuotes(aQuoteOf(book, { text: 'Kept words.', comment: 'Mine.', spoiler: true, location: { kind: 'page', number: 12 } }));
    renderApp('/library/quotes', en);

    expect(await screen.findByText('Kept words.')).toBeVisible();
    expect(screen.getByText('Mine.')).toBeVisible();
    expect(screen.getByText('Octavia Butler · p. 12')).toBeVisible();
    expect(screen.getByRole('link', { name: 'Kindred' })).toHaveAttribute('href', `/books/${book.edition.id}`);
    expect(screen.getByText('1 quote')).toBeVisible();
  });

  it('invites to add one from a book', async () => {
    fakeQuotes();
    renderApp('/library/quotes', en);

    expect(await screen.findByText('Keep the passages you love here: you add one from a book’s page.')).toBeVisible();
    expect(screen.getByRole('link', { name: 'Go to my books' })).toHaveAttribute('href', '/library');
  });

  it('sorts by book, pages then chapters then neither, and remembers it', async () => {
    const zoo = anItem('Zoo');
    const ada = anItem('Ada');
    const quotes = [
      aQuoteOf(zoo, { id: '1', text: 'Zoo' }),
      aQuoteOf(ada, { id: '2', text: 'Ada, nowhere' }),
      aQuoteOf(ada, { id: '3', text: 'Ada, chapter 1', location: { kind: 'chapter', number: 1 } }),
      aQuoteOf(ada, { id: '4', text: 'Ada, page 90', location: { kind: 'page', number: 90 } }),
      aQuoteOf(ada, { id: '5', text: 'Ada, page 9', location: { kind: 'page', number: 9 } }),
    ];
    fakeQuotes(...quotes);
    const first = renderApp('/library/quotes', en);
    expect(await screen.findByText('Zoo', { selector: 'blockquote' })).toBeVisible();
    expect(passages()).toEqual(quotes.map((quote) => quote.text));

    await first.user.click(screen.getByRole('button', { name: /Newest first/ }));
    await first.user.click(await screen.findByRole('menuitemradio', { name: 'By book' }));
    const byBook = ['Ada, page 9', 'Ada, page 90', 'Ada, chapter 1', 'Ada, nowhere', 'Zoo'];
    await waitFor(() => {
      expect(passages()).toEqual(byBook);
    });
    expect(first.router.state.location.search).toEqual({ sort: 'book' });
    first.unmount();

    fakeQuotes(...quotes);
    renderApp('/library/quotes', en);
    expect(await screen.findByRole('button', { name: /By book/ })).toBeVisible();
    expect(passages()).toEqual(byBook);
  });

  it('searches the passage, the comment, the title and the Authors', async () => {
    fakeQuotes(
      aQuoteOf(anItem('Kindred', { author: 'Butler' }), { text: 'First.' }),
      aQuoteOf(anItem('Piranesi'), { text: 'Second.', comment: 'Été' }),
    );
    const { user, router } = renderApp('/library/quotes', en);

    await user.type(await screen.findByRole('searchbox'), 'ete');
    expect(await screen.findByText('1 of 2')).toBeVisible();
    expect(passages()).toEqual(['Second.']);
    expect(router.state.location.search).toEqual({ q: 'ete' });

    await user.clear(screen.getByRole('searchbox'));
    await user.type(screen.getByRole('searchbox'), 'butler');
    await waitFor(() => {
      expect(passages()).toEqual(['First.']);
    });

    await user.type(screen.getByRole('searchbox'), 'zzz');
    expect(await screen.findByText('No quote matches.')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Clear search' }));
    await waitFor(() => {
      expect(passages()).toHaveLength(2);
    });
  });

  it('copies the passage alone, and says when it cannot', async () => {
    fakeQuotes(aQuoteOf(anItem('Kindred'), { text: 'Kept words.', comment: 'Mine.' }));
    const { user } = renderApp('/library/quotes', en);
    const write = vi.spyOn(navigator.clipboard, 'writeText');

    await user.click(await screen.findByRole('button', { name: 'Copy the passage 1 from Kindred' }));
    expect(write).toHaveBeenCalledWith('Kept words.');
    expect(await screen.findByRole('button', { name: 'Copied' })).toBeVisible();

    write.mockRejectedValueOnce(new Error('denied'));
    await user.click(screen.getByRole('button', { name: 'Copied' }));
    expect(within(await screen.findByRole('alert')).getByText(/Couldn’t copy/)).toBeInTheDocument();
  });

  it('keeps the list beside a book opened from it, marking the Quote chosen', async () => {
    const book = anItem('Kindred');
    fakeQuotes(aQuoteOf(book, { id: 'a', text: 'One.' }), aQuoteOf(book, { id: 'b', text: 'Two.' }));
    const { user } = renderApp('/library/quotes', en);
    server.use(...bookHandlers(book.edition));
    await screen.findByText('Two.');

    const [, second] = screen.getAllByRole('link', { name: 'Kindred' });
    if (!second) throw new Error('no second Quote');
    await user.click(second);

    const list = await screen.findByRole('navigation', { name: 'Your list' });
    const current = within(list)
      .getAllByRole('link')
      .filter((link) => link.getAttribute('aria-current') === 'page');
    // The placeholder cover says the title too.
    expect(current.map((link) => link.textContent)).toEqual(['KindredKindredTwo.']);
  });
});
