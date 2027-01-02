import { getListLibraryItemLoansUrl } from '@shelf/contract';
import type { Library, LibraryItemView, LibraryView, OwnLibraryItem } from '@shelf/contract/model';

export const graceId = '01936f7e-0000-7000-8000-000000000002';

export const ownLibraryId = '01936f7e-0000-7000-8000-000000000001';

/** Where the Loans of one of your items are read. */
export const itemLoansUrl = (itemId: string) => getListLibraryItemLoansUrl(ownLibraryId, itemId);

export function aLibrary(name: string | null, changes: Partial<Library> = {}): Library {
  return { id: graceId, is_own: false, created_at: '2026-01-01T00:00:00Z', owner: { id: `user-${name}`, display_name: name }, ...changes };
}

/** An item as someone else's Library returns it. */
export function aViewItem(item: OwnLibraryItem): LibraryItemView {
  const { id, edition, ownership, lent, rating, notes, tags, reading_status: status } = item;
  return { id, edition, ownership, lent, rating, notes, tags, reading_status: status };
}

export function aLibraryView(name: string | null, items: OwnLibraryItem[], changes: Partial<Library> = {}): LibraryView {
  return { library: aLibrary(name, changes), items: items.map((item) => aViewItem(item)) };
}
