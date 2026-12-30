import { useState, type ReactNode } from 'react';

import { useMutation } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { latestPress } from '@/components/feedback/latest-press';
import { useFindLosses, useRemoveItem } from '@/domain/library-item/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

interface RemovalOptions {
  /** Runs once the item is gone from the list. */
  onRemoved?: () => void;
  /** Where the focus goes when no trigger opened the question. */
  onCloseAutoFocus?: (event: Event) => void;
}

/** Removing a book. It asks first only when something recorded would go, and names it. */
export function useRemoval(item: OwnLibraryItem, { onRemoved = () => undefined, onCloseAutoFocus }: RemovalOptions = {}) {
  const { t } = useTranslation('libraryItem');
  const language = useLanguage();
  // Kept once the dialog is closed, so that its text stays while it fades out.
  const [asked, setAsked] = useState<{ losses: string[]; openLoan: 'lent' | 'borrowed' | null } | null>(null);
  const [isAsking, setIsAsking] = useState(false);
  const remove = useRemoveItem(item, onRemoved);
  const findLosses = useFindLosses(item);
  const check = useMutation({
    // Only reads what would be lost.
    meta: { modifies: [] },
    mutationFn: findLosses,
    onSuccess: ({ losses, openLoan }) => {
      if (openLoan === null && losses.length === 0) {
        remove.mutate();
        return;
      }
      setAsked({ losses: losses.map((loss) => t(`removal.${loss}`)), openLoan });
      setIsAsking(true);
    },
  });
  const list = asked ? formatList(asked.losses, language) : '';
  const openKey = asked?.openLoan === 'lent' ? 'removal.stillLent' : 'removal.stillBorrowed';
  const stillOpen = asked?.openLoan ? t(openKey) : null;

  const dialog: ReactNode = (
    <ConfirmDialog
      isOpen={isAsking}
      onOpenChange={setIsAsking}
      title={t('removal.title', { title: item.edition.title })}
      description={[list ? t('removal.description', { losses: list }) : null, stillOpen].filter(Boolean).join(' ')}
      cancel={t('removal.cancel')}
      confirm={t('removal.confirm')}
      onConfirm={() => {
        remove.mutate();
      }}
      onCloseAutoFocus={onCloseAutoFocus}
    />
  );

  return {
    // `check` first: with nothing to ask about, it calls `remove`.
    ...latestPress(check, remove),
    isBusy: check.isPending || remove.isPending,
    start: () => {
      if (check.isPending || remove.isPending) return;
      check.mutate();
    },
    dialog,
  };
}
