import { describe, expect, it } from 'vitest';

import type { AudibleBook } from '@/domain/library-item/audible-import';
import { anItem } from '@/test/library';

import { chosenOf, NO_CHOICES, rowsOf } from './review';

const book: AudibleBook = {
  asin: 'B000000001',
  title: 'Kindred',
  authors: [],
  series: [],
  isBought: true,
  passes: [{ started_on: '2025-01-05', finished_on: '2025-01-05' }],
};
const item = anItem('Kindred');
const suggested = { suggestion: item.edition, item };

describe('reviewing an Audible export', () => {
  it('takes the suggested Edition, and what you have of it, until it is declined', () => {
    const [accepted] = rowsOf([book], [suggested], NO_CHOICES);
    const declined = rowsOf([book], [suggested], { ...NO_CHOICES, declined: [book.asin] });

    expect(accepted?.review.note).toBe('willRead');
    expect(declined[0]?.review.note).toBeUndefined();
    expect(chosenOf(declined)).toEqual([{ book, editionId: undefined }]);
  });

  it('drops the dates only of a book you have not read', () => {
    const read = anItem('Kindred', { finished: '2024-01-01' });
    const choices = { ...NO_CHOICES, undated: [book.asin] };

    expect(rowsOf([book], [{ edition: item.edition, item }], choices)[0]?.book.passes).toEqual([{}]);
    expect(rowsOf([book], [{ edition: read.edition, item: read }], choices)[0]?.book.passes).toEqual(book.passes);
  });

  it('has a row only for the books looked up', () => {
    expect(rowsOf([book, { ...book, asin: 'B000000002' }], [{}], NO_CHOICES)).toHaveLength(1);
  });
});
