import type { OwnLibraryItem } from '@shelf/contract/model';

import { useReadingActions } from './ReadingActions';

/** Start or finish a book of yours from a list that is not your Library. */
export function RowActions({ item, linkId }: Readonly<{ item: OwnLibraryItem; linkId: string }>) {
  const { actions } = useReadingActions(
    item,
    {
      keepInPlace: () => undefined,
      takeFocus: () => {
        document.querySelector<HTMLElement>(`#${CSS.escape(linkId)}`)?.focus({ preventScroll: true });
      },
    },
    { isCompact: true },
  );
  return actions;
}
