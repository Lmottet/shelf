import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Ownership } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';

const size = 'h-10 max-sm:h-11';

/** Owned, Wishlist and borrowed, one press each. */
export function AddButtons({
  title,
  isBusy,
  onPick,
  isFirstSubmit = false,
}: Readonly<{ title: string; isBusy: boolean; onPick: (how: Ownership) => void; isFirstSubmit?: boolean }>) {
  const { t } = useTranslation('addBook');
  const isNamed = title !== '';
  return (
    <div className='flex flex-wrap justify-center gap-2 sm:justify-start'>
      {(['owned', 'wishlist', 'borrowed'] as const).map((how) => {
        const isSubmit = isFirstSubmit && how === 'owned';
        return (
          <Button
            key={how}
            type={isSubmit ? 'submit' : 'button'}
            variant={how === 'owned' ? 'default' : 'outline'}
            className={size}
            disabled={isBusy}
            aria-label={isNamed ? t(`${how}Book`, { title }) : undefined}
            onClick={
              isSubmit
                ? undefined
                : () => {
                    onPick(how);
                  }
            }
          >
            {t(how)}
          </Button>
        );
      })}
    </div>
  );
}

interface ChoicesProps {
  /** Missing for a book Hexbound doesn't have yet, which nobody can have added. */
  editionId?: string;
  title: string;
  isBusy: boolean;
  error: unknown;
  onPick: (how: Ownership) => void;
  onOwnIt: (itemId: string) => void;
}

/** What can be done with the book shown, after saying whether you have it already. */
export function Choices({ editionId, title, isBusy, error, onPick, onOwnIt }: Readonly<ChoicesProps>) {
  const { t } = useTranslation(['addBook', 'errors']);
  const items = useOwnItems();
  const failure = error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null;
  const held = editionId === undefined ? undefined : items.data?.find((item) => item.edition.id === editionId);

  // Nothing is offered before we know you don't have it.
  if (editionId !== undefined && !items.data) {
    return items.isError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : <Loading />;
  }

  if (!held) {
    return (
      <>
        <AddButtons title={title} isBusy={isBusy} onPick={onPick} />
        {failure}
      </>
    );
  }

  return (
    <>
      <p className='font-medium'>{t(`have.${held.ownership}`)}</p>
      <div className='flex flex-wrap items-center justify-center gap-3 sm:justify-start'>
        {held.ownership === 'owned' ? null : (
          <Button
            className={size}
            disabled={isBusy}
            onClick={() => {
              onOwnIt(held.id);
            }}
          >
            {t(held.ownership === 'wishlist' ? 'gotIt' : 'ownNow')}
          </Button>
        )}
        <Link
          to='/books/$editionId'
          params={{ editionId: held.edition.id }}
          className='rounded-sm py-2 text-sm font-medium text-primary underline underline-offset-4 focus-ring'
        >
          {t('seeBook')}
        </Link>
      </div>
      {failure}
    </>
  );
}
