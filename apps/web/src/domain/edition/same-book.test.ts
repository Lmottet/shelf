import { describe, expect, it } from 'vitest';

import { authorKey, bareTitle, unnumbered } from './same-book';

describe('comparing two books', () => {
  it.each([
    ['The Way of Kings (The Stormlight Archive, Book 1)', 'The Way of Kings'],
    ['The Salt Lantern (Light Novel) [Unabridged]', 'The Salt Lantern'],
    ['The Queen’s Gambit', 'The Queen’s Gambit'],
    ['Harry Potter (1 of 2)', 'Harry Potter (1 of 2)'],
    ['Eragon, Book 2', 'Eragon, Book 2'],
  ])('reads the title of “%s” as “%s”', (title, bare) => {
    expect(bareTitle(title)).toBe(bare);
  });

  it('drops a closing number where asked', () => {
    expect(unnumbered('Eragon, Book 2')).toBe('Eragon');
  });

  it('takes a name written with other dots, spaces, case or accents as the same', () => {
    expect(authorKey('J. K. Rowling')).toBe(authorKey('j.k. rówling'));
  });
});
