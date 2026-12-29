import { useTranslation } from 'react-i18next';

import { readingStatusLabelKey } from '@shelf/shared';

import { useOwnItems } from '@/domain/library-item/queries';

/**
 * The "yours" mark of a book in a list that is not your own Library: that you have it or want it,
 * and where you are with it. Other books, and all of them until your Library is read, have none.
 */
export function useYours() {
  const { t } = useTranslation(['libraryItem', 'domain']);
  const items = useOwnItems();
  const byEdition = new Map(items.data?.map((item) => [item.edition.id, item]));
  return (editionId: string): string | null => {
    const item = byEdition.get(editionId);
    if (!item) return null;
    const have = t(item.ownership === 'wishlist' ? 'yours.wishlist' : 'yours.have');
    return item.reading_status === 'not_started' ? have : t('yours.mark', { have, status: t(readingStatusLabelKey(item.reading_status)) });
  };
}
