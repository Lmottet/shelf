import { useState } from 'react';

import { useMutation, useQueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { createReading, updateLibraryItem, updateReading } from '@shelf/contract';
import type { LengthChange, OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey, libraryKeys } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/lib/api';

import { lengthFields, today, useItemSaved } from './items';
import { LengthDialog } from './LengthDialog';
import { RatingInput } from './Rating';

function isLengthUnknown({ edition }: OwnLibraryItem): boolean {
  return edition[lengthFields[edition.format]] == null;
}

/** Says a book just finished is so, and takes its rating. `given` is the one being saved. */
function AfterFinishing({
  title,
  finished,
  rating,
  given,
  onRate,
}: Readonly<{ title: string; finished: boolean; rating: number | null; given: number | null; onRate: (rating: number) => void }>) {
  const { t } = useTranslation('library');
  const note = rating ? 'actions.finishedRated' : 'actions.finished';
  return (
    <>
      {/* There before it says anything, so that what it then says is announced. */}
      <p role='status' className='text-sm empty:sr-only'>
        {finished ? t(note) : null}
      </p>
      {finished ? <RatingInput title={title} rating={given ?? rating ?? 0} onRate={onRate} /> : null}
    </>
  );
}

/** Start a book not started, finish one being read, then rate it: one press each, dated today. */
export function ReadingActions({ item, finished, onFinished }: Readonly<{ item: OwnLibraryItem; finished: boolean; onFinished: () => void }>) {
  const { t } = useTranslation(['library', 'errors']);
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState(false);
  const { title } = item.edition;
  const saved = useItemSaved(item.id);
  // A refusal may mean the list is out of date: read it again.
  const refresh = () => void queryClient.invalidateQueries({ queryKey: libraryKeys.all });

  const start = useMutation({
    mutationFn: (length?: LengthChange) => unwrap(createReading(item.id, { started_on: today(), length })),
    onSuccess: (reading, length) =>
      saved((held) => ({
        ...held,
        reading_status: 'reading',
        current_reading: reading,
        progress: null,
        edition: { ...held.edition, ...length },
      })),
    onError: refresh,
  });
  const finish = useMutation({
    mutationFn: (readingId: string) => unwrap(updateReading(item.id, readingId, { finished_on: today(), outcome: 'finished' })),
    onSuccess: (reading) => {
      onFinished();
      return saved((held) => ({ ...held, reading_status: 'finished', current_reading: reading, progress: null }));
    },
    onError: refresh,
  });
  const rate = useMutation({
    mutationFn: (rating: number) => unwrap(updateLibraryItem(item.id, { rating })),
    onSuccess: (_, rating) => saved((held) => ({ ...held, rating })),
    onError: refresh,
  });

  const error = start.error ?? finish.error ?? rate.error;
  const reading = item.reading_status === 'reading' ? item.current_reading : null;

  return (
    <div className='flex flex-col items-start gap-1'>
      {item.reading_status === 'not_started' ? (
        <Button
          variant='outline'
          size='sm'
          disabled={start.isPending}
          aria-label={t('actions.startBook', { title })}
          onClick={() => {
            if (isLengthUnknown(item)) setAsking(true);
            else start.mutate(undefined);
          }}
        >
          {t('actions.start')}
        </Button>
      ) : null}
      {reading ? (
        <Button
          variant='outline'
          size='sm'
          disabled={finish.isPending}
          aria-label={t('actions.finishBook', { title })}
          onClick={() => {
            finish.mutate(reading.id);
          }}
        >
          {t('actions.finish')}
        </Button>
      ) : null}
      {reading || finished ? (
        <AfterFinishing
          title={title}
          finished={finished}
          rating={item.rating ?? null}
          given={rate.isPending ? rate.variables : null}
          onRate={rate.mutate}
        />
      ) : null}
      {error && !asking ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      {asking ? (
        <LengthDialog
          format={item.edition.format}
          error={start.error ? t(errorMessageKey(start.error)) : null}
          isBusy={start.isPending}
          onCancel={() => {
            start.reset();
            setAsking(false);
          }}
          onStart={(length) => {
            // Closed once saved: a failure keeps what was typed.
            start.mutate(length, {
              onSuccess: () => {
                setAsking(false);
              },
            });
          }}
        />
      ) : null}
    </div>
  );
}
