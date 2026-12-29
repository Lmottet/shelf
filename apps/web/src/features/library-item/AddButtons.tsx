import { useTranslation } from 'react-i18next';

import type { Ownership } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';

const size = 'h-10 max-sm:h-11';

/** Owned, Wishlist and borrowed, one press each. */
export function AddButtons({
  title,
  isBusy,
  onPick,
  isFirstSubmit = false,
}: Readonly<{ title: string; isBusy: boolean; onPick: (how: Ownership) => void; isFirstSubmit?: boolean }>) {
  const { t } = useTranslation('libraryItem');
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
            aria-label={isNamed ? t(`add.${how}Book`, { title }) : undefined}
            onClick={
              isSubmit
                ? undefined
                : () => {
                    onPick(how);
                  }
            }
          >
            {t(`add.${how}`)}
          </Button>
        );
      })}
    </div>
  );
}
