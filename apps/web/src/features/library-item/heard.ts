import type { Edition, OwnLibraryItem } from '@shelf/contract/model';

import { useOwnItems } from '@/domain/library-item/queries';
import { fold } from '@/utils/fold';

// What an Edition adds to a title, in brackets, that says nothing of which book it is.
const BRACKETED = /[([][^()[\]]*[)\]]/g;
const ADDED = /\b(?:book|series|edition|unabridged|novel|dramatized|trilogy|saga)\b/;
const NUMBERED = /, book \d+$/;

const titleOf = ({ title }: Edition) =>
  fold(title)
    .replaceAll(BRACKETED, (group) => (ADDED.test(group) ? '' : group))
    .replaceAll(/ {2,}/g, ' ')
    .trim();
// "J.K." and "J. K." are one person.
const authorOf = ({ authors }: Edition) => fold(authors[0]?.name ?? '').replaceAll(/[. ]/g, '');

const known = new WeakMap<readonly OwnLibraryItem[], ReadonlySet<string>>();

/** The books of yours finished as an audiobook, each by its title and first Author. */
function listened(items: readonly OwnLibraryItem[]): ReadonlySet<string> {
  let books = known.get(items);
  if (!books) {
    const heard = items.filter((item) => item.edition.format === 'audio' && item.reading_status === 'finished');
    books = new Set(
      heard.flatMap(({ edition }) => {
        const title = titleOf(edition);
        // A print title seldom ends with its number where an audiobook's does.
        return [title, title.replace(NUMBERED, () => '')].map((one) => `${one}|${authorOf(edition)}`);
      }),
    );
    known.set(items, books);
  }
  return books;
}

/** Whether you have finished this book as an audiobook, this Edition not being one. */
export function useHeard(): (edition: Edition) => boolean {
  const { data } = useOwnItems();
  return (edition) => data !== undefined && edition.format !== 'audio' && listened(data).has(`${titleOf(edition)}|${authorOf(edition)}`);
}
