import type { OwnLibraryItem } from '@shelf/contract/model';

import type { ActingPage } from '@/features/library-item/page';
import { focusBook } from '@/features/shelves/focus';

/** What the shelves give each of their books. */
export interface ShelfBookProps {
  item: OwnLibraryItem;
  /** While the list is sorted by it, so that the order can be read. */
  isFinishDateShown: boolean;
  onOpen: () => void;
  keepInPlace: () => void;
  onRemoved: () => void;
}

export function shelfPage({ item, keepInPlace }: Pick<ShelfBookProps, 'item' | 'keepInPlace'>): ActingPage {
  return {
    keepInPlace,
    takeFocus: () => {
      focusBook(item.id);
    },
  };
}
