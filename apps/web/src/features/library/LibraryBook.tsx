import { useReadingActions } from '@/features/library-item/ReadingActions';
import { BookEntry } from '@/features/shelves/BookEntry';

import { shelfPage, type ShelfBookProps } from './shelf-book';

/** A book of My library: started, finished and rated where it stands. */
export function LibraryBook(props: Readonly<ShelfBookProps>) {
  const reading = useReadingActions(props.item, shelfPage(props), { isCompact: true, menu: 'all', isLengthOffered: true });
  return (
    // Just finished here: the stars below take the rating, so none are shown above.
    <BookEntry {...props} isRatingShown={!reading.isJustFinished}>
      {reading.actions}
    </BookEntry>
  );
}
