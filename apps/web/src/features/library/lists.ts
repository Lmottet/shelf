import type { ComponentType } from 'react';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { librarySorts, wishlistSorts, type Sort } from '@/features/shelves/criteria';

import { LibraryBook } from './LibraryBook';
import type { ShelfBookProps } from './shelf-book';
import { WishlistBook } from './WishlistBook';

/** What makes My library and the Wishlist differ, on the same shelves. */
export interface BookList {
  /** Names the list's strings, and the sort this browser keeps for it. */
  name: 'library' | 'wishlist';
  isListed: (item: OwnLibraryItem) => boolean;
  /** The orders it offers, the default first. */
  sorts: readonly Sort[];
  isFilterable: boolean;
  Book: ComponentType<ShelfBookProps>;
}

export const myLibrary: BookList = {
  name: 'library',
  isListed: (item) => item.ownership !== 'wishlist',
  sorts: librarySorts,
  isFilterable: true,
  Book: LibraryBook,
};

export const wishlist: BookList = {
  name: 'wishlist',
  isListed: (item) => item.ownership === 'wishlist',
  sorts: wishlistSorts,
  isFilterable: false,
  Book: WishlistBook,
};
