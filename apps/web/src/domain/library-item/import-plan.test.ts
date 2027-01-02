import { describe, expect, it } from 'vitest';

import type { Reading } from '@shelf/contract/model';

import { anItem, aReading } from '@/test/library';

import { planFor } from './import-plan';

const first = { started_on: '2025-01-05', finished_on: '2025-01-05' };
const second = { started_on: '2026-02-01', finished_on: '2026-02-01' };
const read = anItem('Kindred', { finished: '2025-01-05' });
const recorded = (dates: Partial<Reading>) => [aReading(read, dates)];

describe('what bringing a book in writes', () => {
  it.each([
    ['a book you do not have', undefined, 'add'],
    ['one you own', anItem('Kindred'), 'skip'],
    ['one you borrowed', anItem('Kindred', { ownership: 'borrowed' }), 'own'],
    ['one on your Wishlist', anItem('Kindred', { ownership: 'wishlist' }), 'own'],
  ])('says what becomes of %s', (_, item, ownership) => {
    expect(planFor([first], item)).toEqual({ ownership, passes: [first] });
  });

  it.each([
    ['one listen of a book already read', [first], recorded(first), []],
    ['the listen still missing after a run that stopped', [first, second], recorded(first), [second]],
    ['none, when something else is recorded', [first, second], recorded({ finished_on: '2024-03-03' }), []],
    ['none, when all are recorded', [first, second], [...recorded(first), ...recorded(second)], []],
  ])('adds %s', (_, passes, there, added) => {
    expect(planFor(passes, read, there).passes).toEqual(added);
  });
});
