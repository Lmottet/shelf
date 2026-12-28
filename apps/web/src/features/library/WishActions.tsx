import { useRef, useState } from 'react';

import { useMutation } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { listItemLoans, listItemQuotes, removeLibraryItem, updateLibraryItem } from '@shelf/contract';
import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';
import { shownLanguage } from '@/libs/i18n';

import { focusBook, useItemSaved } from './items';
import { useLibraryRefresh } from './reading';

/** "Got it" and "Remove", for a book on the Wishlist. Removing asks first only when something recorded would go, and names it. */
export function WishActions({ item, onGot, onRemoved }: Readonly<{ item: OwnLibraryItem; onGot: () => void; onRemoved: () => void }>) {
  const { t, i18n } = useTranslation(['library', 'errors']);
  const buttonRef = useRef<HTMLButtonElement>(null);
  // Kept once the dialog is closed, so that its text stays while it fades out.
  const [losses, setLosses] = useState<string[]>([]);
  const [asking, setAsking] = useState(false);
  const { title } = item.edition;
  const saved = useItemSaved(item.id);
  const refresh = useLibraryRefresh();

  const got = useMutation({
    mutationFn: () => unwrap(updateLibraryItem(item.id, { ownership: 'owned' })),
    onSuccess: async () => {
      await saved((held) => ({ ...held, ownership: 'owned' }));
      focusBook(item.id);
    },
    onError: refresh,
  });
  const remove = useMutation({
    mutationFn: () => unwrap(removeLibraryItem(item.id)),
    onSuccess: async () => {
      await saved(() => null);
      onRemoved();
    },
    onError: refresh,
  });
  // The item itself shows its rating, notes, Tags and Reading status, but not its Quotes or past Loans.
  const check = useMutation({
    mutationFn: async () => {
      const [quotes, loans] = await Promise.all([unwrap(listItemQuotes(item.id)), unwrap(listItemLoans(item.id))]);
      return [
        item.rating ? t('removal.rating') : null,
        item.notes ? t('removal.notes') : null,
        item.tags.length > 0 ? t('removal.tags') : null,
        item.reading_status === 'not_started' ? null : t('removal.readings'),
        quotes.length > 0 ? t('removal.quotes') : null,
        loans.length > 0 ? t('removal.loans') : null,
      ].filter((loss) => loss !== null);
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
          disabled={isBusy}
          aria-label={t('actions.gotBook', { title })}
          onClick={() => {
            check.reset();
            remove.reset();
            onGot();
            got.mutate();
          }}
        >
          {t('actions.gotIt')}
        </Button>
        <Button
          ref={buttonRef}
          variant='ghost'
          size='sm'
          disabled={isBusy}
          aria-label={t('actions.removeBook', { title })}
          onClick={() => {
            got.reset();
            remove.reset();
            check.mutate();
          }}
        >
          {t('actions.remove')}
        </Button>
      </div>
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      <AlertDialog open={asking} onOpenChange={setAsking}>
        <AlertDialogContent
          onCloseAutoFocus={(event) => {
            // No trigger opens this one: back to Remove, if it is still there.
            event.preventDefault();
            buttonRef.current?.focus();
          }}
        >
          <AlertDialogHeader>
            <AlertDialogTitle>{t('removal.title', { title })}</AlertDialogTitle>
            <AlertDialogDescription>
              {t('removal.description', { losses: new Intl.ListFormat(shownLanguage(i18n)).format(losses) })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t('removal.cancel')}</AlertDialogCancel>
            <AlertDialogAction
              variant='destructive'
              onClick={() => {
                remove.mutate();
              }}
            >
              {t('removal.confirm')}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
