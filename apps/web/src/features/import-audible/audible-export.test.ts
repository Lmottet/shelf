import { describe, expect, it } from 'vitest';

import { aHistoryCsv, aLibraryCsv, aZip, listened } from '@/test/audible';

import { ExportError, readExport } from './audible-export';

const csv = (text: string) => new File([text], 'Library.csv');
async function read(library: Record<string, string>[], history: Record<string, string>[] = []) {
  const files = { 'Your Audible Library/Library.csv': aLibraryCsv(library), 'x/Listening History.csv': aHistoryCsv(history) };
  const zip = await aZip(files);
  return readExport(new File([zip], 'Audible.zip'));
}

describe('reading an Audible export', () => {
  it('reads the books of a zip, without podcasts, returned books and translators', async () => {
    const books = await read([
      { ASIN: 'B000000001', Title: 'Salt &amp; Lanterns', Authors: 'Mira Vale,Tom Orr - translator', 'Length in Minutes': '700', Language: 'en' },
      { ASIN: 'B000000002', Title: 'A podcast', 'Content Type': 'Podcast' },
      { ASIN: 'B000000003', Title: 'Sent back', Ownership: 'Revoked' },
      { ASIN: 'B000000004', Title: 'On loan from a membership', 'Acquisition Method': 'Not Available' },
    ]);

    expect(books.map((book) => [book.title, book.isBought])).toEqual([
      ['Salt & Lanterns', true],
      ['On loan from a membership', false],
    ]);
    expect(books[0]).toMatchObject({ authors: ['Mira Vale'], duration_minutes: 700, language: 'eng' });
  });

  it('takes out of a title the number its Series already says', async () => {
    const series = 'asin:B1,title:Nights';
    const books = await read([
      { ASIN: 'B000000001', Title: 'Dusk (Nights, Book 1)', 'Book Series Info': series },
      { ASIN: 'B000000002', Title: 'Midnight, Book 2', 'Book Series Info': series },
      // No Series would say it.
      { ASIN: 'B000000003', Title: 'Dawn, Book 3' },
    ]);

    expect(books.map((book) => book.title)).toEqual(['Dusk', 'Midnight', 'Dawn, Book 3']);
  });

  it('proposes a Series position only when sure of it', async () => {
    const info = 'asin:B1,title:The Lantern Cycle,asin:B2,title:Lantern, Tides';
    const books = await read([
      { ASIN: 'B000000001', Subtitle: 'The Lantern Cycle, Book Three', 'Book Series Info': info },
      { ASIN: 'B000000002', Subtitle: 'The Lantern Cycle: The Salt War, Book 1', 'Book Series Info': info },
      { ASIN: 'B000000003', Subtitle: 'Book 2', 'Book Series Info': 'asin:B3,title:Nights' },
      { ASIN: 'B000000004', Subtitle: 'Book 2', 'Book Series Info': 'asin:B3,title:Nights' },
    ]);

    expect(books.map((book) => book.series)).toEqual([
      [
        { name: 'The Lantern Cycle', position: '3' },
        { name: 'Lantern, Tides', position: '' },
      ],
      [
        { name: 'The Lantern Cycle', position: '' },
        { name: 'Lantern, Tides', position: '' },
      ],
      [{ name: 'Nights', position: '' }],
      [{ name: 'Nights', position: '' }],
    ]);
  });

  it('dates each listen through, and only those', async () => {
    const books = await read(
      [
        { ASIN: 'B000000001', Title: 'Twice', 'Is Finished': 'Yes' },
        { ASIN: 'B000000002', Title: 'History starts late', 'Is Finished': 'Yes' },
        { ASIN: 'B000000003', Title: 'Never to the end', 'Is Finished': 'Yes' },
        { ASIN: 'B000000004', Title: 'Half way' },
        { ASIN: 'B000000005', Title: 'Marked, never played', 'Is Finished': 'Yes' },
      ],
      [
        listened('B000000001', '2025-01-01', 0, 50),
        listened('B000000001', '2025-01-01', 0, 50),
        listened('B000000001', '2025-01-09', 50, 100),
        listened('B000000001', '2026-03-01', 0, 100),
        listened('B000000001', '2026-04-01', 0, 100, 'Preview'),
        listened('B000000002', '2025-02-02', 10.5, 100),
        listened('B000000003', '2025-02-02', 0, 60),
        listened('B000000004', '2025-02-02', 0, 50),
      ],
    );

    expect(books.map((book) => book.passes)).toEqual([
      [
        { started_on: '2025-01-01', finished_on: '2025-01-09' },
        { started_on: '2026-03-01', finished_on: '2026-03-01' },
      ],
      [{ finished_on: '2025-02-02' }],
      [{}],
      [],
      [{}],
    ]);
  });

  it('takes Library.csv alone, and says what else it was given', async () => {
    const alone = aLibraryCsv([{ ASIN: 'B000000001', 'Is Finished': 'Yes' }]);
    expect(await readExport(csv(alone))).toMatchObject([{ passes: [{}] }]);
    await expect(readExport(csv('Title\nOne'))).rejects.toMatchObject(new ExportError('missingColumn'));
    await expect(readExport(new File(['nope'], 'photo.zip'))).rejects.toMatchObject(new ExportError('notExport'));
  });
});
