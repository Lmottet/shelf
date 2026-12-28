import { useState } from 'react';

import { useMutation, useQueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { createReading, updateLibraryItem, updateReading } from '@shelf/contract';
import type { LengthChange, OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey, libraryKeys } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/lib/api';

import { today } from './items';
import { LengthDialog } from './LengthDialog';
import { RatingInput } from './Rating';

function isLengthUnknown({ edition }: OwnLibraryItem): boolean {
  if (edition.format === 'audio') return edition.duration_minutes == null;
  return (edition.format === 'ebook' ? edition.chapter_count : edition.page_count) == null;
}

/** Start a book not started, finish one being read, then rate it: one press each, dated today. */
export function ReadingActions({ item, finished, onFinished }: Readonly<{ item: OwnLibraryItem; finished: boolean; onFinished: () => void }>) {
  const { t } = useTranslation(['library', 'errors']);
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState(false);
  const { title } = item.edition;
  // Awaited, so that the button stays busy until the list shows what was done.
  const refresh = () => queryClient.invalidateQueries({ queryKey: libraryKeys.all });

  const start = useMutation({
    mutationFn: (length?: LengthChange) => unwrap(createReading(item.id, { started_on: today(), length })),
    onSuccess: refresh,
  });
  const finish = useMutation({
    mutationFn: (readingId: string) => unwrap(updateReading(item.id, readingId, { finished_on: today(), outcome: 'finished' })),
    onSuccess: async () => {
      onFinished();
      await refresh();
    },
  });
  const rate = useMutation({
    mutationFn: (rating: number) => unwrap(updateLibraryItem(item.id, { rating })),
    onSuccess: refresh,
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
      {finished ? (
        <>
          {item.rating ? null : (
            <p role='status' className='text-sm'>
              {t('actions.finished')}
            </p>
          )}
          <RatingInput title={title} rating={(rate.isPending ? rate.variables : item.rating) ?? 0} onRate={rate.mutate} />
        </>
      ) : null}
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      {asking ? (
        <LengthDialog
          format={item.edition.format}
          onCancel={() => {
            setAsking(false);
          }}
          onStart={(length) => {
            setAsking(false);
            start.mutate(length);
          }}
        />
      ) : null}
    </div>
  );
}
