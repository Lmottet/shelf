import type { CorrectEdition, Edition, Format } from '@shelf/contract/model';
import { normalizeIsbn } from '@shelf/shared';

import { isManual } from '@/domain/edition/field-rules';
import { splitMinutes } from '@/domain/library-item/length';
import { withAuthor, type ChosenAuthor } from '@/features/edition-fields/AuthorsField';

/** The correction form, everything as typed. */
export interface BookValues {
  title: string;
  authors: ChosenAuthor[];
  /** A name still in the Authors field. */
  author: string;
  format: Format;
  pages: string;
  chapters: string;
  hours: string;
  minutes: string;
  year: string;
  language: string;
  isbn: string;
  cover: string;
}

const typed = (value: number | null | undefined) => (value == null ? '' : String(value));
const numberOf = (value: string) => (value === '' ? null : Number(value));

export function valuesOf(edition: Edition): BookValues {
  const duration = edition.duration_minutes == null ? null : splitMinutes(edition.duration_minutes);
  return {
    title: edition.title,
    authors: [...edition.authors],
    author: '',
    format: edition.format,
    pages: typed(edition.page_count),
    chapters: typed(edition.chapter_count),
    hours: typed(duration?.hours),
    minutes: typed(duration?.minutes),
    year: typed(edition.publication_year),
    language: edition.language ?? '',
    isbn: edition.isbn13 ?? '',
    cover: edition.cover_url ?? '',
  };
}

const authorKeys = (authors: readonly ChosenAuthor[]) => JSON.stringify(authors.map((author) => author.id ?? { name: author.name }));

/**
 * What the form changes of the saved book: only that is sent, and an emptied field as `null`. A
 * provider's book never sends its ISBN, which the API refuses even unchanged.
 */
export function correctionOf(values: BookValues, edition: Edition): CorrectEdition {
  const saved = valuesOf(edition);
  const change: CorrectEdition = {};
  if (values.title.trim() !== saved.title.trim()) change.title = values.title.trim();
  const authors = withAuthor(values.authors, values.author);
  if (authorKeys(authors) !== authorKeys(saved.authors)) {
    change.authors = authors.map((author) => (author.id ? { id: author.id } : { name: author.name }));
  }
  if (values.format !== saved.format) change.format = values.format;
  if (values.pages !== saved.pages) change.page_count = numberOf(values.pages);
  if (values.chapters !== saved.chapters) change.chapter_count = numberOf(values.chapters);
  if (values.hours !== saved.hours || values.minutes !== saved.minutes) {
    change.duration_minutes = values.hours === '' && values.minutes === '' ? null : Number(values.hours) * 60 + Number(values.minutes);
  }
  if (values.year !== saved.year) change.publication_year = numberOf(values.year);
  if (values.language !== saved.language) change.language = values.language || null;
  if (values.cover.trim() !== saved.cover) change.cover_url = values.cover.trim() || null;
  if (isManual(edition)) {
    const isbn = normalizeIsbn(values.isbn);
    if (isbn !== (edition.isbn13 ?? null)) change.isbn13 = isbn;
  }
  return change;
}
