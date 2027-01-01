// When each book was listened to, from the stretches of the listening history.

import { groupBy } from '@/utils/group';

export interface Pass {
  /** `YYYY-MM-DD`; none when unknown. */
  started_on?: string;
  finished_on?: string;
}

interface Stretch {
  /** The days it began and ended on: one listened past midnight has two. */
  startDay: string;
  day: string;
  from: number;
  to: number;
}

/** What a pass must have heard of the book, and where it must get to. */
const HEARD = 0.8;
const END = 0.95;
/** A pass first heard past this had begun before the history does. */
const LATE_START = 0.1;

const isDay = (text: string) => /^\d{4}-\d{2}-\d{2}$/.test(text);
const byDay = (a: string, b: string) => a.localeCompare(b);

/** The share of the book the stretches cover, what was heard twice counted once. */
function covered(stretches: readonly Stretch[], length: number) {
  let total = 0;
  let reached = 0;
  const inOrder = stretches.toSorted((a, b) => a.from - b.from);
  for (const { from, to } of inOrder) {
    if (to <= reached) continue;
    total += to - Math.max(from, reached);
    reached = to;
  }
  return total / length;
}

/**
 * The Readings a book's history tells of: one for each time it was listened through. A book Audible
 * calls finished has one even when the history never shows it whole.
 */
function passesOf(stretches: readonly Stretch[], length: number, isFinished: boolean): Pass[] {
  const isToEnd = (stretch: Stretch) => stretch.to >= END * length;
  const passes: Pass[] = [];
  const inOrder = stretches.toSorted((a, b) => byDay(a.day, b.day));
  const days = groupBy(inOrder, (stretch) => stretch.day);
  let heard: Stretch[] = [];
  for (const [day, played] of days) {
    heard.push(...played);
    const hasEnded = played.some((stretch) => isToEnd(stretch));
    if (!hasEnded || covered(heard, length) < HEARD) continue;
    const opening = heard.filter((stretch) => stretch.day === heard[0]?.day);
    const isLate = opening.every((stretch) => stretch.from > LATE_START * length);
    const first = opening.map((stretch) => stretch.startDay).toSorted(byDay)[0];
    passes.push(isLate ? { finished_on: day } : { started_on: first, finished_on: day });
    heard = [];
  }
  if (!isFinished || passes.length > 0) return passes;
  const last = inOrder.findLast((stretch) => isToEnd(stretch));
  return [last ? { finished_on: last.day } : {}];
}

/** A row of `Listening History.csv` as a stretch of the book itself; samples and previews are not. */
function stretchOf(row: Record<string, string>) {
  const day = row['End Date'] ?? '';
  const began = row['Start Date'] ?? '';
  const startDay = isDay(began) && began <= day ? began : day;
  const from = Number(row['Start Position Milliseconds']);
  const to = Number(row['End Position Milliseconds']);
  const length = Number(row['Book Length Milliseconds']);
  const isHeard = Number.isFinite(from) && Number.isFinite(to) && to > from && Number.isFinite(length) && length > 0;
  return isHeard && row['Audio Type'] === 'FullTitle' && isDay(day) ? { startDay, day, from, to, length } : null;
}

/** What gives each ASIN its passes, from the rows of `Listening History.csv`. */
export function listening(rows: readonly Record<string, string>[]) {
  const books = new Map<string, { length: number; stretches: Map<string, Stretch> }>();
  for (const row of rows) {
    const stretch = stretchOf(row);
    if (!stretch) continue;
    const { startDay, day, from, to, length } = stretch;
    const book = books.get(row['ASIN'] ?? '') ?? { length: 0, stretches: new Map<string, Stretch>() };
    book.length = Math.max(book.length, length);
    // The export repeats a stretch once for each name the book goes by.
    book.stretches.set(`${day} ${from} ${to}`, { startDay, day, from, to });
    books.set(row['ASIN'] ?? '', book);
  }
  return (asin: string, isFinished: boolean): Pass[] => {
    const book = books.get(asin);
    if (!book) return isFinished ? [{}] : [];
    return passesOf(Array.from(book.stretches.values()), book.length, isFinished);
  };
}
