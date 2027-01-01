// A User's Audible data export, as Amazon sends it: the books of `Library.csv`, dated by `Listening History.csv`.

import { LIMITS } from '@shelf/shared';

import type { AudibleBook } from '@/domain/library-item/audible-import';
import { groupBy } from '@/utils/group';

import { parseCsv } from './csv';
import { listening } from './dates';
import { seriesOf, withoutNumber } from './series';
import { readFromZip } from './zip';

const LIBRARY = 'Library.csv';
const HISTORY = 'Listening History.csv';
const REQUIRED = ['ASIN', 'Title', 'Authors'];
const LANGUAGES: Record<string, string> = { en: 'eng', fr: 'fre', de: 'ger', es: 'spa', it: 'ita', pt: 'por', da: 'dan' };

/** What is wrong with the file given, as the key of the message saying so. */
export class ExportError extends Error {
  readonly key: 'notExport' | 'missingColumn';

  constructor(key: 'notExport' | 'missingColumn') {
    super(key);
    this.key = key;
  }
}

// The export writes `&amp;` and the like.
const decoded = (text: string) => new DOMParser().parseFromString(text, 'text/html').documentElement.textContent.trim();

// By code points, as the API counts them.
const cut = (text: string, most: number) => Array.from(text).slice(0, most).join('');

function bookOf(row: Record<string, string>, passes: ReturnType<typeof listening>): AudibleBook | null {
  const asin = row['ASIN'] ?? '';
  const title = cut(decoded(row['Title'] ?? ''), LIMITS.title);
  const isBook = row['Content Type'] !== 'Podcast' && row['Ownership'] !== 'Revoked';
  if (!title || !isBook || !/^[0-9A-Z]{10}$/.test(asin)) return null;
  const minutes = Number(row['Length in Minutes']);
  return {
    asin,
    title,
    // A translator is not an Author.
    authors: decoded(row['Authors'] ?? '')
      .split(',')
      .map((name) => cut(name.trim(), LIMITS.name))
      .filter((name) => name !== '' && name !== 'Not Available' && !name.endsWith(' - translator'))
      .slice(0, LIMITS.editionAuthors),
    language: LANGUAGES[row['Language'] ?? ''],
    duration_minutes: Number.isSafeInteger(minutes) && minutes >= 1 && minutes <= LIMITS.minutes ? minutes : undefined,
    series: seriesOf(decoded(row['Book Series Info'] ?? ''), decoded(row['Subtitle'] ?? ''), title),
    // What was not bought is likely a membership's: listed, but not taken unless ticked.
    isBought: row['Acquisition Method'] === 'Purchase',
    passes: passes(asin, row['Is Finished'] === 'Yes'),
  };
}

const placeKey = ({ name, position }: { name: string; position: string }) => `${name.toLowerCase()}|${position}`;

/** Two books of one Series cannot both be at a position, so neither is. */
function withoutClashes(books: AudibleBook[]): AudibleBook[] {
  const places = books.flatMap((book) => book.series).filter((place) => place.position);
  const taken = groupBy(places, placeKey);
  return books.map((book) => {
    const series = book.series.map((place) => ((taken.get(placeKey(place))?.length ?? 0) > 1 ? { ...place, position: '' } : place));
    // Only a number that is kept may leave the title.
    return { ...book, title: withoutNumber(book.title, series), series };
  });
}

function parsed(text: string) {
  try {
    return parseCsv(text);
  } catch {
    throw new ExportError('notExport');
  }
}

/** The books of the zip, or of `Library.csv` alone, whose dates then stay unknown. Nothing leaves the browser. */
export async function readExport(file: File): Promise<AudibleBook[]> {
  let files: Map<string, string>;
  try {
    files = file.name.toLowerCase().endsWith('.csv')
      ? new Map([[LIBRARY, await file.text()]])
      : await readFromZip(await file.arrayBuffer(), [LIBRARY, HISTORY]);
  } catch {
    throw new ExportError('notExport');
  }
  const library = files.get(LIBRARY);
  if (library === undefined) throw new ExportError('notExport');
  const { columns, rows } = parsed(library);
  if (REQUIRED.some((column) => !columns.includes(column))) throw new ExportError('missingColumn');
  const passes = listening(parsed(files.get(HISTORY) ?? '').rows);
  return withoutClashes(rows.map((row) => bookOf(row, passes)).filter((book) => book !== null));
}
