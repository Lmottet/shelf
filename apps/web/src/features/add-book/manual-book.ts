import type { CreateManualEdition, Format } from '@shelf/contract/model';
import { normalizeIsbn } from '@shelf/shared';

import { typedLength } from '@/domain/library-item/length';
import { withAuthor, type ChosenAuthor } from '@/features/edition-fields/AuthorsField';

export interface ManualValues {
  title: string;
  authors: ChosenAuthor[];
  /** A name still in the Authors field. */
  author: string;
  format: Format;
  isbn: string;
  hours: string;
  count: string;
  year: string;
  language: string;
  cover: string;
}

export const emptyBook = (isbn: string): ManualValues => ({
  title: '',
  authors: [],
  author: '',
  format: 'physical',
  isbn,
  hours: '',
  count: '',
  year: '',
  language: '',
  cover: '',
});

/** What the API takes for a form that passed its rules. */
export function editionOf(values: ManualValues): CreateManualEdition {
  const { format, language, year, cover, isbn } = values;
  return {
    title: values.title.trim(),
    authors: withAuthor(values.authors, values.author).map((author) => (author.id ? { id: author.id } : { name: author.name })),
    format,
    isbn13: normalizeIsbn(isbn),
    ...typedLength(format, Number(values.hours), Number(values.count)),
    publication_year: year ? Number(year) : null,
    language: language || null,
    cover_url: cover.trim() || null,
  };
}
