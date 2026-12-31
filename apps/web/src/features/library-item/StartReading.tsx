import { Play, RotateCcw } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useStartReading } from '@/domain/library-item/queries';

import type { ActingPage } from './page';

interface StartReadingProps {
  item: OwnLibraryItem;
  page: ActingPage;
  again?: boolean;
  isLead?: boolean;
  /** Where many books stand together: the icon alone, named for who cannot see it. */
  isCompact?: boolean;
  onStarted?: () => void;
}

const wording = {
  start: { text: 'actions.start', named: 'actions.startBook', Icon: Play },
  again: { text: 'actions.readAgain', named: 'actions.readAgainBook', Icon: RotateCcw },
} as const;

/** Start, or `again` once finished or abandoned, in one press. */
export function StartReading({ item, page, again = false, isLead = false, isCompact = false, onStarted }: Readonly<StartReadingProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const start = useStartReading(item);
  const isOffered = item.reading_status === 'not_started' || (again && item.reading_status !== 'reading');
  const { text, named, Icon } = wording[again ? 'again' : 'start'];
  const label = t(named, { title: item.edition.title });
  const shape = isCompact
    ? ({ size: 'icon-sm', className: 'max-sm:size-11', title: label } as const)
    : ({ size: 'sm', className: 'max-sm:h-11', children: t(text) } as const);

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
          size={shape.size}
          className={shape.className}
          title={'title' in shape ? shape.title : undefined}
          disabled={start.isPending}
          aria-label={label}
          onClick={begin}
        >
          <Icon aria-hidden />
          {'children' in shape ? shape.children : null}
        </Button>
      ) : null}
      {start.error ? <ErrorAlert>{t(errorMessageKey(start.error))}</ErrorAlert> : null}
    </>
  );
}
