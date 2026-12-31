import { describe, expect, it } from 'vitest';

import { anItem } from '@/test/library';

import { isNarrowed, noFilters, select } from './criteria';

const earthsea = (position: number) => [{ series_id: 'e', name: 'Earthsea', position, label: null }];
const items = [
  anItem('Tehanu', { author: 'Ursula K. Le Guin', series: earthsea(4), rating: 3 }),
  anItem('Été', { author: 'Albert Camus', tags: ['calm'], format: 'ebook' }),
  anItem('A Wizard of Earthsea', { author: 'Ursula K. Le Guin', series: earthsea(1), rating: 5, finished: '2026-03-01' }),
  anItem('Stoner', { author: 'John Williams', tags: ['calm', 'sad'], finished: '2026-05-01' }),
];
const saga = (position: number) => [{ series_id: 's', name: 'Saga', position, label: null }];
const titles = (...args: Parameters<typeof select>) => select(...args).map((item) => item.edition.title);

describe('select', () => {
  it('searches titles, Authors and Series, every word, ignoring case and accents', () => {
    expect(titles(items, { q: 'ete' }, 'added', 'fr')).toEqual(['Été']);
    expect(titles(items, { q: 'guin EARTHSEA' }, 'added', 'fr')).toEqual(['A Wizard of Earthsea', 'Tehanu']);
  });

  it('narrows by several Tags and widens by several choices of one filter', () => {
    expect(titles(items, { tags: ['calm', 'sad'] }, 'added', 'fr')).toEqual(['Stoner']);
    expect(titles(items, { format: ['ebook', 'audio'] }, 'added', 'fr')).toEqual(['Été']);
    expect(titles(items, { status: ['finished', 'not_started'] }, 'added', 'fr')).toHaveLength(4);
  });

  it('ignores apostrophes, and the dots of initials', () => {
    const books = [anItem('The Philosopher’s Stone', { author: 'J. K. Rowling' }), anItem('L’Étranger', { author: 'Albert Camus' })];
    expect(titles(books, { q: 'philosophers' }, 'added', 'fr')).toEqual(['The Philosopher’s Stone']);
    expect(titles(books, { q: "philosopher's" }, 'added', 'fr')).toEqual(['The Philosopher’s Stone']);
    expect(titles(books, { q: 'j.k. rowling' }, 'added', 'fr')).toEqual(['The Philosopher’s Stone']);
    expect(titles(books, { q: "l'etranger" }, 'added', 'fr')).toEqual(['L’Étranger']);
  });

  it('keeps a Series together under its most common first Author when sorting by Author', () => {
    const books = [
      anItem('Saga 3', { author: 'Ann Abel', series: saga(3) }),
      anItem('Saga 2', { author: 'Zoe Zed', series: saga(2) }),
      anItem('Saga 1', { author: 'Ann Abel', series: saga(1) }),
      anItem('Middle', { author: 'Max Moss' }),
    ];
    expect(titles(books, {}, 'author', 'fr')).toEqual(['Saga 1', 'Saga 2', 'Saga 3', 'Middle']);
    // Searching one out does not move it to its own Author.
    expect(titles(books, { q: 'm' }, 'author', 'fr')).toEqual(['Middle']);
  });

  it('sorts by each order', () => {
    expect(titles(items, {}, 'added', 'fr')).toEqual(['Stoner', 'A Wizard of Earthsea', 'Été', 'Tehanu']);
    expect(titles(items, {}, 'title', 'fr')).toEqual(['A Wizard of Earthsea', 'Été', 'Stoner', 'Tehanu']);
    // Camus, Guin (in Series order), Williams.
    expect(titles(items, {}, 'author', 'fr')).toEqual(['Été', 'A Wizard of Earthsea', 'Tehanu', 'Stoner']);
    expect(titles(items, {}, 'rating', 'fr').slice(0, 2)).toEqual(['A Wizard of Earthsea', 'Tehanu']);
    expect(titles(items, {}, 'finished', 'fr').slice(0, 2)).toEqual(['Stoner', 'A Wizard of Earthsea']);
  });
});

describe('whether a list is narrowed', () => {
  it.each([
    ['nothing is asked', {}],
    ['only spaces are typed', { q: '  ' }],
    ['every filter is left out', noFilters],
  ])('is not when %s', (_, criteria) => {
    expect(isNarrowed(criteria)).toBe(false);
  });

  it.each([{ q: 'dune' }, { status: ['reading' as const] }, { lent: true as const }, { others: true as const }, { tags: ['1'] }])(
    'is by %o',
    (criteria) => {
      expect(isNarrowed(criteria)).toBe(true);
    },
  );
});
