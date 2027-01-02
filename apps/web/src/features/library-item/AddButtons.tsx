import { useId } from 'react';

import { BookCheck, Bookmark, Handshake } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Edition, Ownership } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';
import { waysToHave } from '@/domain/library-item/rules';

const icons = { owned: BookCheck, wishlist: Bookmark, borrowed: Handshake } as const;

/** Owned, Wishlist and borrowed, one press each. */
export function AddButtons({
  title,
  isBusy,
  onPick,
  isFirstSubmit = false,
  lead = 'owned',
  isAtStart = false,
  format,
}: Readonly<{
  title: string;
  isBusy: boolean;
  onPick: (how: Ownership) => void;
  isFirstSubmit?: boolean;
  lead?: Ownership;
  /** In a card, whose lines all start at its edge; else centred on a phone. */
  isAtStart?: boolean;
  /** The book's: it says which of the three are offered. */
  format: Edition['format'];
}>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  const isNamed = title !== '';
  const offered = waysToHave(format);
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
