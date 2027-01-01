import { Play, RotateCcw } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useStartReading } from '@/domain/library-item/queries';
import { cn } from '@/utils/cn';

import type { ActingPage } from './page';

interface StartReadingProps {
  item: OwnLibraryItem;
  page: ActingPage;
  again?: boolean;
  isLead?: boolean;
  /** Three books stand side by side on a phone: the word alone fits under one. */
  isOnShelf?: boolean;
  onStarted?: () => void;
}

const wording = {
  start: { text: 'actions.start', named: 'actions.startBook', Icon: Play },
  again: { text: 'actions.readAgain', named: 'actions.readAgainBook', Icon: RotateCcw },
  // A book given up was never read: it is not read again.
  startOver: { text: 'actions.startOver', named: 'actions.startOverBook', Icon: RotateCcw },
} as const;

/** Start, or `again` once finished or abandoned, in one press. */
export function StartReading({ item, page, again = false, isLead = false, isOnShelf = false, onStarted }: Readonly<StartReadingProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const start = useStartReading(item);
  const isOffered = item.reading_status === 'not_started' || (again && item.reading_status !== 'reading');
  const repeated = item.reading_status === 'abandoned' ? 'startOver' : 'again';
  const { text, named, Icon } = wording[again ? repeated : 'start'];
  const label = t(named, { title: item.edition.title });

  const begin = () => {
    page.keepInPlace();
    start.mutate(undefined, {
      onSuccess: () => {
        onStarted?.();
        page.takeFocus();
      },
    });
  };

  return (
    <>
      {isOffered ? (
        // Sage where it is what a page is for; on a shelf it is one of many.
        <Button
          variant={isLead ? 'default' : 'outline'}
          size='sm'
          className={cn('max-sm:h-11', isOnShelf && 'max-sm:px-2 max-sm:text-xs max-sm:has-[>svg]:px-2')}
          disabled={start.isPending}
          aria-label={label}
          onClick={begin}
        >
          <Icon aria-hidden className={isOnShelf ? 'max-sm:hidden' : undefined} />
          {t(text)}
        </Button>
      ) : null}
      {start.error ? <ErrorAlert>{t(errorMessageKey(start.error))}</ErrorAlert> : null}
    </>
  );
}
