import { useState } from 'react';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { holdInPlace, select, type Criteria, type ListName, type Sort } from './criteria';

const inList = {
  library: (item: OwnLibraryItem) => item.ownership !== 'wishlist',
  wishlist: (item: OwnLibraryItem) => item.ownership === 'wishlist',
};

/**
 * What stands on a list's shelves, following fresh data, except for what you acted on here: it
 * keeps its place until the search, the filters or the sort change, and stays on this list until
 * you leave it, so that one marked "Got it" stays on the Wishlist.
 */
export function useShelved(items: readonly OwnLibraryItem[], list: ListName, criteria: Criteria, sort: Sort, language: string) {
  const key = JSON.stringify({ ...criteria, sort });
  const [held, setHeld] = useState<{ key: string; places: ReadonlyMap<string, number> }>(() => ({ key, places: new Map() }));
  if (held.key !== key) setHeld({ key, places: new Map() });
  const [kept, setKept] = useState<ReadonlySet<string>>(() => new Set());

  const listed = items.filter((item) => inList[list](item) || kept.has(item.id));
  const selected = select(listed, criteria, sort, language).map((item) => item.id);
  const ids = held.key === key ? holdInPlace(selected, held.places) : selected;
  const byId = new Map(items.map((item) => [item.id, item]));

  return {
    listed,
    shown: ids.flatMap((id) => byId.get(id) ?? []),
    keep: (id: string, place: number) => {
      setHeld((before) => ({ key, places: new Map(before.places).set(id, place) }));
      setKept((before) => new Set(before).add(id));
    },
  };
}
