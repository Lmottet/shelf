import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useFinishReading, useRating } from '@/domain/library-item/queries';

import { focusBook } from './focus';
import { RatingInput } from './Rating';
import { StartReading } from './StartReading';

interface ReadingActionsProps {
  item: OwnLibraryItem;
  finished: boolean;
  onFinished: () => void;
  /** Something is about to change the book: its list holds it where it is. */
  onAct: () => void;
}

/** Says a book just finished is so, and takes its rating. */
function AfterFinishing({ item, finished, onAct }: Readonly<Pick<ReadingActionsProps, 'item' | 'finished' | 'onAct'>>) {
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
            onAct();
            rate.mutate(picked);
          }}
        />
      ) : null}
      {rate.error ? <ErrorAlert>{t(errorMessageKey(rate.error))}</ErrorAlert> : null}
    </>
  );
}

/** Start a book not started, finish one being read, then rate it: one press each, dated today. */
export function ReadingActions({ item, finished, onFinished, onAct }: Readonly<ReadingActionsProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const finish = useFinishReading(item);
  const reading = item.reading_status === 'reading' ? item.current_reading : null;

  return (
    <div className='flex flex-col items-start gap-1'>
      <StartReading item={item} onAct={onAct} />
      {reading ? (
        <Button
          variant='secondary'
          size='sm'
          className='max-sm:h-11'
          disabled={finish.isPending}
          aria-label={t('actions.finishBook', { title: item.edition.title })}
          onClick={() => {
            onAct();
            finish.mutate(reading.id, {
              onSuccess: () => {
                onFinished();
                focusBook(item.id);
              },
            });
          }}
        >
          {t('actions.finish')}
        </Button>
      ) : null}
      {finish.error ? <ErrorAlert>{t(errorMessageKey(finish.error))}</ErrorAlert> : null}
      {reading || finished ? <AfterFinishing item={item} finished={finished} onAct={onAct} /> : null}
    </div>
  );
}
