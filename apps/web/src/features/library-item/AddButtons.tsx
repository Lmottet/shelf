import { useId } from 'react';

import { BookCheck, Bookmark, Handshake } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Ownership } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';

const icons = { owned: BookCheck, wishlist: Bookmark, borrowed: Handshake } as const;

/** Owned, Wishlist and borrowed, one press each. */
export function AddButtons({
  title,
  isBusy,
  onPick,
  isFirstSubmit = false,
  lead = 'owned',
  isAtStart = false,
  isLendable = true,
}: Readonly<{
  title: string;
  isBusy: boolean;
  onPick: (how: Ownership) => void;
  isFirstSubmit?: boolean;
  lead?: Ownership;
  /** In a card, whose lines all start at its edge; else centred on a phone. */
  isAtStart?: boolean;
  /** An audiobook is not handed over: it is not offered as borrowed. */
  isLendable?: boolean;
}>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  const isNamed = title !== '';
  const offered = isLendable ? (['owned', 'wishlist', 'borrowed'] as const) : (['owned', 'wishlist'] as const);
  const first = offered.find((how) => how === lead) ?? 'owned';
  return (
    <div className={`flex flex-col gap-1.5 sm:items-start ${isAtStart ? 'items-start' : 'items-center'}`}>
      <p id={id} className='text-sm text-muted-foreground'>
        {t('add.as')}
      </p>
      <div role='group' aria-labelledby={id} className={`flex flex-wrap gap-2 sm:justify-start ${isAtStart ? 'justify-start' : 'justify-center'}`}>
        {offered.map((how) => {
          const isSubmit = isFirstSubmit && how === first;
          const Icon = icons[how];
          return (
            <Button
              key={how}
              type={isSubmit ? 'submit' : 'button'}
              variant={how === first ? 'default' : 'outline'}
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
