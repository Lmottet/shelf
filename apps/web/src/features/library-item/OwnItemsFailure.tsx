import { useTranslation } from 'react-i18next';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { useOwnItems } from '@/domain/library-item/queries';

/** For a list marked with what is yours: says so when your books could not be read. */
export function OwnItemsFailure() {
  const { t } = useTranslation('libraryItem');
  const items = useOwnItems();
  return items.isLoadingError ? <LoadFailure error={items.error} message={t('yours.failed')} onRetry={() => void items.refetch()} /> : null;
}
