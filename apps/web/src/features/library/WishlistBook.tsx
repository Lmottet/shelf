import { WishActions } from '@/features/library-item/WishActions';
import { BookEntry } from '@/features/shelves/BookEntry';

import { shelfPage, type ShelfBookProps } from './shelf-book';

/** A book of the Wishlist: got, or removed. One marked "Got it" stays where it is, as one of your books. */
export function WishlistBook(props: Readonly<ShelfBookProps>) {
  const isGot = props.item.ownership !== 'wishlist';
  return (
    <BookEntry {...props} isGot={isGot}>
      {isGot ? null : <WishActions item={props.item} page={shelfPage(props)} onRemoved={props.onRemoved} />}
    </BookEntry>
  );
}
