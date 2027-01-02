import { useId } from 'react';

import { Link, useNavigate } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Badge } from '@/components/ui/badge';
import { useOwnItems } from '@/domain/library-item/queries';
import { isLenderUnknown } from '@/domain/library-item/take';
import { AddButtons } from '@/features/library-item/AddButtons';
import { useReadingActions } from '@/features/library-item/ReadingActions';
import { useTakeBook } from '@/features/library-item/use-take-book';

import { Failure, textLink } from './Parts';

const card = 'flex flex-col gap-3 rounded-2xl border bg-card p-4 shadow-sm';
const heading = 'flex flex-wrap items-center gap-2 rounded-sm text-base font-semibold focus-ring';

function Strip({ item, headingId }: Readonly<{ item: OwnLibraryItem; headingId: string }>) {
  const { t } = useTranslation(['book', 'domain']);
  const status = item.reading_status;
  const isWished = item.ownership === 'wishlist';
  const { actions } = useReadingActions(item, {
    keepInPlace: () => undefined,
    takeFocus: () => {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`#${CSS.escape(headingId)}`)?.focus());
    },
  });
  return (
    <section aria-labelledby={headingId} className={card}>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <h2 id={headingId} tabIndex={-1} className={heading}>
          {t(isWished ? 'onYourWishlist' : 'yourCopy')}
          {item.ownership === 'borrowed' ? <Badge>{t('hasBorrowed')}</Badge> : null}
          {status === 'not_started' ? null : <Badge variant={status === 'reading' ? 'primary' : 'neutral'}>{t(readingStatusLabelKey(status))}</Badge>}
        </h2>
        {actions}
      </div>
      <Link to='/books/$editionId' params={{ editionId: item.edition.id }} search={{}} className={`${textLink} self-start touch-link text-sm`}>
        {t(isWished ? 'seeYourWishlist' : 'seeYours')}
      </Link>
    </section>
  );
}

/** A book you do not have: the three ways to have it, where its owner is looked at. */
function Missing({ edition, headingId, onAsk }: Readonly<{ edition: Edition; headingId: string; onAsk: (isAsking: boolean) => void }>) {
  const { t } = useTranslation('book');
  const navigate = useNavigate();
  const take = useTakeBook((item, loan) => {
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`#${CSS.escape(headingId)}`)?.focus());
    if (!isLenderUnknown(item.ownership, loan)) return;
    // Closed before its Loan could be recorded: who lent it is asked again on your own view.
    onAsk(true);
    void navigate({ to: '/books/$editionId', params: { editionId: edition.id }, search: {} });
  });
  return (
    <section aria-labelledby={headingId} className={`${card} items-start`}>
      <h2 id={headingId} className={heading}>
        {t('notYours')}
      </h2>
      <AddButtons
        isAtStart
        title={edition.title}
        isBusy={take.isBusy}
        isLendable={edition.format !== 'audio'}
        onPick={(how) => {
          take.add(edition, how);
        }}
      />
      <Failure error={take.error} />
    </section>
  );
}

/** While someone else's copy is shown: where you stand with the book, and the next thing to do. */
export function YourStrip({ edition, onAsk }: Readonly<{ edition: Edition; onAsk: (isAsking: boolean) => void }>) {
  const items = useOwnItems();
  const headingId = useId();
  // Nothing is said of yours before it is known.
  if (!items.data) return items.isError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : null;
  const item = items.data.find((held) => held.edition.id === edition.id);
  return item ? <Strip key={item.id} item={item} headingId={headingId} /> : <Missing edition={edition} headingId={headingId} onAsk={onAsk} />;
}
