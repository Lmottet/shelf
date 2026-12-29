import { useReadingActions } from '@/features/library-item/ReadingActions';
import { WishActions } from '@/features/library-item/WishActions';
import { BookEntry } from '@/features/shelves/BookEntry';

import { shelfPage, type ShelfBookProps } from './shelf-book';

/** A book of the Wishlist: got, or removed. One marked "Got it" stays where it is, as one of your books. */
export function WishlistBook(props: Readonly<ShelfBookProps>) {
  const isGot = props.item.ownership !== 'wishlist';
  const reading = useReadingActions(props.item, shelfPage(props), { isCompact: true });
  return (
    <BookEntry {...props} isGot={isGot} isRatingShown={!reading.isJustFinished}>
      {isGot ? null : (
        <div className='flex flex-col items-start gap-1'>
          {reading.actions}
          <WishActions item={props.item} page={shelfPage(props)} onRemoved={props.onRemoved} />
        </div>
      )}
    </BookEntry>
  );
}
