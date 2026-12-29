import { linkOptions } from '@tanstack/react-router';

/** The id of a book's link among those being read, where focus goes back to. */
export const readingId = (itemId: string) => `reading-${itemId}`;

export const tabLinks = (libraryId: string) =>
  ({
    books: linkOptions({ to: '/libraries/$libraryId', params: { libraryId }, activeOptions: { exact: true, includeSearch: false } }),
    wishlist: linkOptions({ to: '/libraries/$libraryId/wishlist', params: { libraryId } }),
    stats: linkOptions({ to: '/libraries/$libraryId/stats', params: { libraryId } }),
  }) as const;
