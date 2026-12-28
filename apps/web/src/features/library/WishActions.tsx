import { useState } from 'react';

import { useMutation, useQueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { listItemLoans, listItemQuotes, removeLibraryItem, updateLibraryItem } from '@shelf/contract';
import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey, libraryKeys } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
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
import { unwrap } from '@/lib/api';
import { shownLanguage } from '@/lib/i18n';

/** "Got it" and "Remove", for a book on the Wishlist. Removing asks first only when something recorded would go, and names it. */
export function WishActions({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t, i18n } = useTranslation(['library', 'errors']);
  const queryClient = useQueryClient();
  const [losses, setLosses] = useState<string[] | null>(null);
  const { title } = item.edition;
  const refresh = () => queryClient.invalidateQueries({ queryKey: libraryKeys.all });

  const got = useMutation({ mutationFn: () => unwrap(updateLibraryItem(item.id, { ownership: 'owned' })), onSuccess: refresh });
  const remove = useMutation({ mutationFn: () => unwrap(removeLibraryItem(item.id)), onSuccess: refresh });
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
      if (found.length > 0) setLosses(found);
      else remove.mutate();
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
            got.mutate();
          }}
        >
          {t('actions.gotIt')}
        </Button>
        <Button
          variant='ghost'
          size='sm'
          disabled={isBusy}
          aria-label={t('actions.removeBook', { title })}
          onClick={() => {
            check.mutate();
          }}
        >
          {t('actions.remove')}
        </Button>
      </div>
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      <AlertDialog
        open={losses !== null}
        onOpenChange={(open) => {
          if (!open) setLosses(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t('removal.title', { title })}</AlertDialogTitle>
            <AlertDialogDescription>
              {t('removal.description', { losses: new Intl.ListFormat(shownLanguage(i18n)).format(losses ?? []) })}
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
