import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { Badge } from '@/components/ui/badge';
import { useOwnItems } from '@/domain/library-item/queries';
import { useReadingActions } from '@/features/library-item/ReadingActions';

function Strip({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'domain']);
  const id = useId();
  const status = item.reading_status;
  const { actions } = useReadingActions(item, {
    keepInPlace: () => undefined,
    takeFocus: () => {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`#${CSS.escape(id)}`)?.focus());
    },
  });
  return (
    <section aria-labelledby={id} className='flex flex-wrap items-center justify-between gap-3 rounded-2xl border bg-card p-4 shadow-sm'>
      <h2 id={id} tabIndex={-1} className='flex items-center gap-2 rounded-sm text-base font-semibold focus-ring'>
        {t('yourCopy')}
        {status === 'not_started' ? null : <Badge variant={status === 'reading' ? 'primary' : 'neutral'}>{t(readingStatusLabelKey(status))}</Badge>}
      </h2>
      {actions}
    </section>
  );
}

/** While someone else's copy is shown: where you stand with yours, and the next thing to do. */
export function YourStrip({ editionId }: Readonly<{ editionId: string }>) {
  const items = useOwnItems();
  const item = items.data?.find((held) => held.edition.id === editionId);
  return item ? <Strip key={item.id} item={item} /> : null;
}
