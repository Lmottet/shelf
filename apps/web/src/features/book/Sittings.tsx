import { useState } from 'react';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, Sitting, SittingTimes } from '@shelf/contract/model';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { latestPress } from '@/components/feedback/latest-press';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useAddSitting, useChangeSitting, useRemoveSitting, useSittings } from '@/domain/library-item/sittings';
import { SittingTimesForm } from '@/features/library-item/SittingTimesForm';
import { useSittingLength } from '@/features/library-item/wording';
import { useLanguage } from '@/libs/i18n';
import { formatMeetingDay, formatMeetingTimes } from '@/utils/format';

import { AskFirst, Failure, touch, useEditing } from './Parts';

/** "Saturday 10 January · 20:00 – 21:00 · 1 h 00"; a running one has only its start. */
export function useSittingLine() {
  const language = useLanguage();
  const length = useSittingLength();
  const [now] = useState(() => Date.now());
  return ({ started_at, ended_at, paused_seconds }: Sitting) => {
    const when = `${formatMeetingDay(started_at, language, now)} · ${formatMeetingTimes(started_at, ended_at, language, now)}`;
    return ended_at ? `${when} · ${length(started_at, ended_at, paused_seconds)}` : when;
  };
}

/** The reading times of one of your Readings: the timer's and those added by hand. */
export function SittingHistory({ item, readingId }: Readonly<{ item: OwnLibraryItem; readingId: string }>) {
  const { t } = useTranslation('book');
  const line = useSittingLine();
  const sittings = useSittings(item.id, readingId);
  const add = useAddSitting();
  const change = useChangeSitting();
  const remove = useRemoveSitting();
  const onDirty = useDirty();
  const { editing, open, close, opener } = useEditing();
  if (!sittings.data) return sittings.isError ? <LoadFailure error={sittings.error} onRetry={() => void sittings.refetch()} /> : <Loading />;

  const presses = latestPress(add, change, remove);
  const where = { itemId: item.id, readingId };
  const start = (key: string) => {
    presses.reset();
    open(key);
  };

  return (
    <div className='flex flex-col items-start gap-1 rounded-lg bg-secondary px-4 py-2'>
      {sittings.data.length === 0 ? <p className='py-2 text-sm text-muted-foreground'>{t('noSittings')}</p> : null}
      <ul className='w-full'>
        {sittings.data.map((sitting) => {
          const said = line(sitting);
          return (
            <li key={sitting.id}>
              {editing === sitting.id ? (
                <div className='py-2'>
                  <SittingTimesForm
                    startedAt={sitting.started_at}
                    endedAt={sitting.ended_at}
                    isBusy={change.isPending}
                    onDirty={onDirty}
                    onCancel={close}
                    onSave={(times: SittingTimes) => {
                      change.mutate({ ...where, sittingId: sitting.id, times }, { onSuccess: close });
                    }}
                  />
                </div>
              ) : (
                <div className='flex flex-wrap items-center justify-between gap-2'>
                  <span className='tabular text-sm'>{said}</span>
                  <span className='flex gap-1'>
                    {/* A running one is stopped by the timer, not corrected here. */}
                    {sitting.ended_at ? (
                      <Button
                        ref={opener(sitting.id)}
                        variant='ghost'
                        size='sm'
                        className={touch}
                        aria-label={t('correctEntry', { entry: said })}
                        onClick={() => {
                          start(sitting.id);
                        }}
                      >
                        {t('correct')}
                      </Button>
                    ) : null}
                    <AskFirst
                      label={t('remove')}
                      name={t('removeEntry', { entry: said })}
                      title={t('removeSittingTitle')}
                      description={said}
                      confirm={t('remove')}
                      isBusy={remove.isPending}
                      onConfirm={() => {
                        remove.mutate({ ...where, sittingId: sitting.id });
                      }}
                    />
                  </span>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      {editing === 'new' ? (
        <div className='py-2'>
          <SittingTimesForm
            isBusy={add.isPending}
            onDirty={onDirty}
            onCancel={close}
            onSave={({ started_at, ended_at }) => {
              // Both were typed: a new one holds nothing to keep.
              if (started_at && ended_at) add.mutate({ ...where, sitting: { started_at, ended_at } }, { onSuccess: close });
            }}
          />
        </div>
      ) : (
        <Button
          aria-label={t('addSitting')}
          ref={opener('new')}
          variant='ghost'
          size='sm'
          className={touch}
          onClick={() => {
            start('new');
          }}
        >
          <Plus aria-hidden />
          {t('short.sitting')}
        </Button>
      )}
      <Failure error={presses.error} />
    </div>
  );
}
