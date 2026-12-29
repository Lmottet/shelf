import { useId } from 'react';

import { BookCheck, Bookmark, Handshake } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Ownership } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';

const size = 'h-10 max-sm:h-11';

const icons = { owned: BookCheck, wishlist: Bookmark, borrowed: Handshake } as const;

/** Owned, Wishlist and borrowed, one press each. */
export function AddButtons({
  title,
  isBusy,
  onPick,
  isFirstSubmit = false,
  lead = 'owned',
}: Readonly<{ title: string; isBusy: boolean; onPick: (how: Ownership) => void; isFirstSubmit?: boolean; lead?: Ownership }>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  const isNamed = title !== '';
  return (
    <div className='flex flex-col items-center gap-1.5 sm:items-start'>
      <p id={id} className='text-sm text-muted-foreground'>
        {t('add.as')}
      </p>
      <div role='group' aria-labelledby={id} className='flex flex-wrap justify-center gap-2 sm:justify-start'>
        {(['owned', 'wishlist', 'borrowed'] as const).map((how) => {
          const isSubmit = isFirstSubmit && how === lead;
          const Icon = icons[how];
          return (
            <Button
              key={how}
              type={isSubmit ? 'submit' : 'button'}
              variant={how === lead ? 'default' : 'outline'}
              className={size}
              disabled={isBusy}
              aria-label={isNamed ? t(`add.${how}Book`, { title }) : undefined}
              onClick={
                isSubmit
                  ? undefined
                  : () => {
                      onPick(how);
                    }
              }
            >
              <Icon aria-hidden />
              {t(`add.${how}`)}
            </Button>
          );
        })}
      </div>
    </div>
  );
}
