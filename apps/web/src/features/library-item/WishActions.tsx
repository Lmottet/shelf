import { useRef } from 'react';

import { BookCheck, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Button } from '@/components/ui/button';
import { useGotIt } from '@/domain/library-item/queries';

import type { ActingPage } from './page';
import { useRemoval } from './Removal';

/** "Got it" and "Remove", for a book on the Wishlist. Removing asks first only when something recorded would go, and names it. */
export function WishActions({ item, page, onRemoved }: Readonly<{ item: OwnLibraryItem; page: ActingPage; onRemoved: () => void }>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const { title } = item.edition;
  const got = useGotIt(() => {
    page.takeFocus();
  });
  const removal = useRemoval(item, {
    onRemoved,
    onCloseAutoFocus: (event) => {
      // No trigger opens this one: back to Remove, if it is still there.
      event.preventDefault();
      buttonRef.current?.focus();
    },
  });

  const { error } = latestPress(got, removal);
  const isBusy = got.isPending || removal.isBusy;

  return (
    <div className='flex flex-col items-start gap-1'>
      <div className='flex flex-wrap gap-1'>
        <Button
          variant='outline'
          size='sm'
          className='max-sm:h-11'
          disabled={isBusy}
          aria-label={t('actions.gotBook', { title })}
          onClick={() => {
            page.keepInPlace();
            got.mutate(item.id);
          }}
        >
          <BookCheck aria-hidden />
          {t('actions.gotIt')}
        </Button>
        <Button
          ref={buttonRef}
          variant='ghost'
          size='sm'
          className='max-sm:h-11'
          disabled={isBusy}
          aria-label={t('actions.removeBook', { title })}
          onClick={() => {
            removal.start();
          }}
        >
          <Trash2 aria-hidden />
          {t('actions.remove')}
        </Button>
      </div>
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      {removal.dialog}
    </div>
  );
}
