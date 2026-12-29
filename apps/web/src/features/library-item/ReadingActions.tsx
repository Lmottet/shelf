import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useFinishReading, useRating } from '@/domain/library-item/queries';
import { cn } from '@/utils/cn';

import type { ActingPage } from './page';
import { RatingInput } from './Rating';
import { StartReading } from './StartReading';

interface ReadingActionsProps {
  item: OwnLibraryItem;
  page: ActingPage;
  /** Finished here, during this visit: the line saying so and the rating stay. */
  finished: boolean;
  onFinished: () => void;
  /** How a page sets Finish among its own controls. */
  finishClassName?: string;
  /** Start is what the page is for. */
  isStartLead?: boolean;
}

/** Says a book just finished is so, and takes its rating. */
function AfterFinishing({ item, finished, page }: Readonly<Pick<ReadingActionsProps, 'item' | 'finished' | 'page'>>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const rate = useRating(item);
  const note = item.rating ? 'actions.finishedRated' : 'actions.finished';
  const rating = rate.isPending ? rate.variables : item.rating;
  return (
    <>
      {/* There before it says anything, so that what it then says is announced. */}
      <p role='status' className='text-sm empty:sr-only'>
        {finished ? t(note) : null}
      </p>
      {finished ? (
        <RatingInput
          title={item.edition.title}
          rating={rating ?? 0}
          onRate={(picked) => {
            page.keepInPlace();
            rate.mutate(picked);
          }}
        />
      ) : null}
      {rate.error ? <ErrorAlert>{t(errorMessageKey(rate.error))}</ErrorAlert> : null}
    </>
  );
}

function Actions({ item, page, finished, onFinished, finishClassName, isStartLead }: Readonly<ReadingActionsProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const finish = useFinishReading(item);
  const reading = item.reading_status === 'reading' ? item.current_reading : null;

  return (
    <div className='flex flex-col items-start gap-1'>
      <StartReading item={item} page={page} isLead={isStartLead} />
      {reading ? (
        <Button
          variant='outline'
          size='sm'
          // Stronger than "Start": it is for the few books being read.
          className={cn('border-primary bg-accent max-sm:h-11', finishClassName)}
          disabled={finish.isPending}
          aria-label={t('actions.finishBook', { title: item.edition.title })}
          onClick={() => {
            page.keepInPlace();
            finish.mutate(reading.id, {
              onSuccess: () => {
                onFinished();
                page.takeFocus();
              },
            });
          }}
        >
          {t('actions.finish')}
        </Button>
      ) : null}
      {finish.error ? <ErrorAlert>{t(errorMessageKey(finish.error))}</ErrorAlert> : null}
      {reading || finished ? <AfterFinishing item={item} finished={finished} page={page} /> : null}
    </div>
  );
}

/**
 * Start a book not started, finish one being read, then rate it: one press each, dated today.
 * `isJustFinished` lets the page leave out its own rating while the one to give stands below.
 */
export function useReadingActions(
  item: OwnLibraryItem,
  page: ActingPage,
  { finishedElsewhere = false, finishClassName = '', isStartLead = false } = {},
) {
  // A book finished elsewhere and not yet said so gets the same line and rating as one finished here.
  const [isJustFinished, setIsJustFinished] = useState(finishedElsewhere);
  const actions = (
    <Actions
      item={item}
      page={page}
      finished={isJustFinished}
      finishClassName={finishClassName}
      isStartLead={isStartLead}
      onFinished={() => {
        setIsJustFinished(true);
      }}
    />
  );
  return { isJustFinished, actions };
}
