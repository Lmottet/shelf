import type { Edition, OwnLibraryItem } from '@shelf/contract/model';

import { authorKey, bareTitle, unnumbered } from '@/domain/edition/same-book';
import { useOwnItems } from '@/domain/library-item/queries';
import { fold } from '@/utils/fold';

const titleOf = ({ title }: Edition) => fold(bareTitle(title));
const authorOf = ({ authors }: Edition) => authorKey(authors[0]?.name ?? '');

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
        return [title, unnumbered(title)].map((one) => `${one}|${authorOf(edition)}`);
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
