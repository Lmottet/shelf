import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, Ownership } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { AddButtons } from '@/features/library-item/AddButtons';

import { useIntent } from './intent';

interface ChoicesProps {
  /** Missing for a book Hexbound doesn't have yet, which nobody can have added. */
  editionId?: string;
  title: string;
  isBusy: boolean;
  format: Edition['format'];
  error: unknown;
  onPick: (how: Ownership) => void;
  onOwnIt: (itemId: string) => void;
}

/** What can be done with the book shown, after saying whether you have it already. */
export function Choices({ editionId, title, isBusy, format, error, onPick, onOwnIt }: Readonly<ChoicesProps>) {
  const { t } = useTranslation(['addBook', 'libraryItem', 'errors']);
  const items = useOwnItems();
  const lead = useIntent();
  const failure = error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null;
  const held = editionId === undefined ? undefined : items.data?.find((item) => item.edition.id === editionId);

  // Nothing is offered before we know you don't have it.
  if (editionId !== undefined && !items.data) {
    return items.isError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : <Loading />;
  }

  if (!held) {
    return (
      <>
        <AddButtons title={title} isBusy={isBusy} onPick={onPick} lead={lead} format={format} />
        {failure}
      </>
    );
  }

  return (
    <>
      <p className='font-medium'>{t(`libraryItem:add.have.${held.ownership}`)}</p>
      <div className='flex flex-wrap items-center justify-center gap-3 sm:justify-start'>
        {held.ownership === 'owned' ? null : (
          <Button
            disabled={isBusy}
            onClick={() => {
              onOwnIt(held.id);
            }}
          >
            {t(held.ownership === 'wishlist' ? 'libraryItem:add.gotIt' : 'libraryItem:add.ownNow')}
          </Button>
        )}
        <Link
          to='/books/$editionId'
          params={{ editionId: held.edition.id }}
          className='rounded-sm py-2 touch-link text-sm font-medium text-primary underline underline-offset-4 focus-ring'
        >
          {t('seeBook')}
        </Link>
      </div>
      {failure}
    </>
  );
}
