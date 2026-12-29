import type { LibraryItemView } from '@shelf/contract/model';

/** What a member's Library holds, by the tab or block that shows it. The API answers oldest first. */
export function sorted(items: readonly LibraryItemView[]) {
  return {
    owned: items.filter((item) => item.ownership !== 'wishlist'),
    wished: items.filter((item) => item.ownership === 'wishlist'),
    // The one logged last first, then the latest added.
    reading: items
      .filter((item) => item.reading_status === 'reading')
      .toReversed()
      .toSorted((a, b) => (b.progress?.on ?? '').localeCompare(a.progress?.on ?? '')),
  };
}
