import { useRef, useState } from 'react';

import { useMutation } from '@tanstack/react-query';

import { BookCheck, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useFindLosses, useGotIt, useRemoveItem } from '@/domain/library-item/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

import type { ActingPage } from './page';

/** "Got it" and "Remove", for a book on the Wishlist. Removing asks first only when something recorded would go, and names it. */
export function WishActions({ item, page, onRemoved }: Readonly<{ item: OwnLibraryItem; page: ActingPage; onRemoved: () => void }>) {
  const language = useLanguage();
  const { t } = useTranslation(['libraryItem', 'errors']);
  const buttonRef = useRef<HTMLButtonElement>(null);
  // Kept once the dialog is closed, so that its text stays while it fades out.
  const [losses, setLosses] = useState<string[]>([]);
  const [asking, setAsking] = useState(false);
  const { title } = item.edition;
  const got = useGotIt(item, () => {
    page.takeFocus();
  });
  const remove = useRemoveItem(item, onRemoved);
  const findLosses = useFindLosses(item);
  const check = useMutation({
    // Only reads what would be lost.
    meta: { modifies: [] },
    mutationFn: async () => {
      const { losses } = await findLosses();
      return losses.map((loss) => t(`removal.${loss}`));
    },
    onSuccess: (found) => {
      if (found.length > 0) {
        setLosses(found);
        setAsking(true);
      } else remove.mutate();
    },
  });

  const error = got.error ?? check.error ?? remove.error;
  const isBusy = got.isPending || check.isPending || remove.isPending;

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
            check.reset();
            remove.reset();
            page.keepInPlace();
            got.mutate();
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
            got.reset();
            remove.reset();
            check.mutate();
          }}
        >
          <Trash2 aria-hidden />
          {t('actions.remove')}
        </Button>
      </div>
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      <ConfirmDialog
        isOpen={asking}
        onOpenChange={setAsking}
        title={t('removal.title', { title })}
        description={t('removal.description', { losses: formatList(losses, language) })}
        cancel={t('removal.cancel')}
        confirm={t('removal.confirm')}
        onConfirm={() => {
          remove.mutate();
        }}
        onCloseAutoFocus={(event) => {
          // No trigger opens this one: back to Remove, if it is still there.
          event.preventDefault();
          buttonRef.current?.focus();
        }}
      />
    </div>
  );
}
