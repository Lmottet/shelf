import { useState } from 'react';

import { useMutation } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { Button } from '@/components/ui/button';
import { findLosses, useRemoveItem } from '@/domain/library-item/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

import { Failure, touch } from './Parts';

/** "Remove from my books". It asks first only when something recorded would go, and names it. */
export function RemoveBook({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const language = useLanguage();
  const [asked, setAsked] = useState<{ losses: string[] } | null>(null);
  const [isAsking, setIsAsking] = useState(false);
  const remove = useRemoveItem(item, () => undefined);
  const check = useMutation({
    mutationFn: () => findLosses(item),
    onSuccess: (losses) => {
      if (losses.length === 0 && !item.lent) {
        remove.mutate();
        return;
      }
      setAsked({ losses: losses.map((loss) => t(`libraryItem:removal.${loss}`)) });
      setIsAsking(true);
    },
  });
  const list = asked ? formatList(asked.losses, language) : '';

  return (
    <div className='flex flex-col items-start gap-2 border-t pt-4'>
      <Button
        variant='ghost'
        size='sm'
        className={`-ml-3 text-destructive ${touch}`}
        disabled={check.isPending || remove.isPending}
        onClick={() => {
          remove.reset();
          check.mutate();
        }}
      >
        {t('removeBook')}
      </Button>
      <Failure error={check.error ?? remove.error} />
      <ConfirmDialog
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        title={t('libraryItem:removal.title', { title: item.edition.title })}
        description={[list ? t('libraryItem:removal.description', { losses: list }) : null, item.lent ? t('stillLent') : null]
          .filter(Boolean)
          .join(' ')}
        cancel={t('libraryItem:removal.cancel')}
        confirm={t('libraryItem:removal.confirm')}
        onConfirm={() => {
          remove.mutate();
        }}
      />
    </div>
  );
}
