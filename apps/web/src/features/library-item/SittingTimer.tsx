import { useEffect, useState, type ReactNode } from 'react';

import { Link } from '@tanstack/react-router';

import { Play, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { RunningSitting, Sitting } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { useChangeSitting, useRemoveSitting, useRunningSitting, useStartSitting, useStopSitting } from '@/domain/library-item/sittings';
import { useLanguage } from '@/libs/i18n';
import { formatShortDateAndTime } from '@/utils/format';

import { SittingTimesForm } from './SittingTimesForm';
import { useSittingLength } from './wording';

const refOf = (held: RunningSitting) => ({ itemId: held.item_id, readingId: held.reading_id, sittingId: held.id });

const isTooLong = (error: unknown) => error instanceof ApiError && error.code === 'sitting_too_long';

/** The time, read again every half minute. */
function useNow() {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => {
      setNow(Date.now());
    }, 30_000);
    return () => {
      clearInterval(timer);
    };
  }, []);
  return now;
}

function Since({ startedAt }: Readonly<{ startedAt: string }>) {
  const { t } = useTranslation('libraryItem');
  const language = useLanguage();
  const length = useSittingLength();
  const now = useNow();
  return (
    <p className='tabular text-sm'>
      {t('timer.since', { time: formatShortDateAndTime(startedAt, language) })} · {length(startedAt, now)}
    </p>
  );
}

/** Since when the timer runs, and Stop where it can just end now. */
function Running({ startedAt, title, isBusy, onStop }: Readonly<{ startedAt: string; title: string; isBusy: boolean; onStop?: () => void }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <>
      <Since startedAt={startedAt} />
      {onStop ? (
        <Button size='sm' className='h-9 max-sm:h-11' disabled={isBusy} aria-label={t('timer.stopBook', { title })} onClick={onStop}>
          <Square aria-hidden />
          {t('timer.stop')}
        </Button>
      ) : null}
    </>
  );
}

interface StoppedProps {
  itemId: string;
  readingId: string;
  sitting: Sitting;
  onSaved: (sitting: Sitting) => void;
  onDirty: (isDirty: boolean) => void;
}

/** How long it ran, and the way to correct it. */
function Stopped({ itemId, readingId, sitting, onSaved, onDirty }: Readonly<StoppedProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const length = useSittingLength();
  const change = useChangeSitting();
  const [isFixing, setIsFixing] = useState(false);
  const endedAt = sitting.ended_at ?? sitting.started_at;
  return (
    <>
      <div className='flex flex-wrap items-center gap-x-3'>
        <p role='status' className='text-sm font-semibold'>
          {t('timer.stopped', { duration: length(sitting.started_at, endedAt) })}
        </p>
        {isFixing ? null : (
          <Button
            variant='link'
            className='px-0 max-sm:h-11'
            onClick={() => {
              setIsFixing(true);
            }}
          >
            {t('timer.fix')}
          </Button>
        )}
      </div>
      {change.error ? <ErrorAlert>{t(errorMessageKey(change.error))}</ErrorAlert> : null}
      {isFixing ? (
        <SittingTimesForm
          startedAt={sitting.started_at}
          endedAt={sitting.ended_at}
          isBusy={change.isPending}
          onDirty={onDirty}
          onCancel={() => {
            setIsFixing(false);
          }}
          onSave={(times) => {
            change.mutate(
              { itemId, readingId, sittingId: sitting.id, times },
              {
                onSuccess: (saved) => {
                  setIsFixing(false);
                  onSaved(saved);
                },
              },
            );
          }}
        />
      ) : null}
    </>
  );
}

function Discard({ isBusy, onDiscard }: Readonly<{ isBusy: boolean; onDiscard: () => void }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <ConfirmDialog
      trigger={
        <Button type='button' variant='ghost' className='h-9 max-sm:h-11' disabled={isBusy}>
          {t('timer.discard')}
        </Button>
      }
      title={t('timer.discardTitle')}
      description={t('timer.discardDescription')}
      cancel={t('timer.cancel')}
      confirm={t('timer.discard')}
      onConfirm={onDiscard}
    />
  );
}

/** The other timer could not be stopped from here: its book can. */
function OpenOther({ sitting }: Readonly<{ sitting: RunningSitting }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <Link to='/books/$editionId' params={{ editionId: sitting.edition_id }} className='rounded-sm text-sm underline focus-ring'>
      {t('timer.open', { title: sitting.title })}
    </Link>
  );
}

interface StartProps {
  title: string;
  /** The timer running on another book, if any. */
  running: RunningSitting | null;
  isBusy: boolean;
  /** `first` is the timer to stop before starting. */
  onStart: (first?: RunningSitting) => void;
}

/** Start, asking first when that stops the timer of another book. */
function Start({ title, running, isBusy, onStart }: Readonly<StartProps>) {
  const { t } = useTranslation('libraryItem');
  const [other, setOther] = useState<RunningSitting | null>(null);
  return (
    <>
      <Button
        variant='outline'
        size='sm'
        className='h-9 max-sm:h-11'
        disabled={isBusy}
        aria-label={t('timer.startBook', { title })}
        onClick={() => {
          if (running) setOther(running);
          else onStart();
        }}
      >
        <Play aria-hidden />
        {t('timer.start')}
      </Button>
      <ConfirmDialog
        isOpen={other !== null}
        onOpenChange={(isOpen) => {
          if (!isOpen) setOther(null);
        }}
        title={t('timer.switchTitle')}
        description={t('timer.switchDescription', { title: other?.title ?? '' })}
        cancel={t('timer.cancel')}
        confirm={t('timer.switch')}
        isHarmless
        onConfirm={() => {
          if (other) onStart(other);
        }}
      />
    </>
  );
}

interface SittingTimerProps {
  itemId: string;
  /** The Reading in progress; without one, a timer can only be stopped. */
  readingId: string | null;
  title: string;
  /** Says whether something typed is not saved yet. */
  onDirty: (isDirty: boolean) => void;
  /** Drawn around the timer, only when there is something to show. */
  frame?: (content: ReactNode) => ReactNode;
}

function Controls({
  itemId,
  readingId,
  title,
  onDirty,
  frame = (content) => content,
  sitting,
}: Readonly<SittingTimerProps & { sitting: RunningSitting | null }>): ReactNode {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const start = useStartSitting();
  const stop = useStopSitting();
  const remove = useRemoveSitting();
  const [stopped, setStopped] = useState<{ readingId: string; sitting: Sitting } | null>(null);
  /** The timer found to be over a day old: it stays so while its end is tried. */
  const [overdue, setOverdue] = useState<string | null>(null);

  const here = sitting?.item_id === itemId ? sitting : null;
  const isNothingToShow = [here, readingId, stopped].every((held) => !held);
  if (isNothingToShow) return null;

  const begin = (first?: RunningSitting) => {
    if (!readingId) return;
    setStopped(null);
    stop.reset();
    start.mutate({ itemId, readingId, running: first ? refOf(first) : undefined });
  };
  const done = (of: string) => (saved: Sitting) => {
    setStopped({ readingId: of, sitting: saved });
  };
  // Over a day, it cannot just end now: the end has to be typed.
  const isEndNeeded = overdue !== null && overdue === here?.id;
  const failure = start.error ?? stop.error ?? remove.error;

  return frame(
    <div className='flex w-full flex-col items-start gap-2'>
      {here ? (
        <Running
          startedAt={here.started_at}
          title={title}
          isBusy={stop.isPending}
          onStop={
            isEndNeeded
              ? undefined
              : () => {
                  start.reset();
                  stop.mutate(refOf(here), {
                    onSuccess: done(here.reading_id),
                    onError: (error) => {
                      if (isTooLong(error)) setOverdue(here.id);
                    },
                  });
                }
          }
        />
      ) : null}
      {!here && stopped ? (
        // A new one for each Sitting: nothing of the last one's form is left open.
        <Stopped
          key={stopped.sitting.id}
          itemId={itemId}
          readingId={stopped.readingId}
          sitting={stopped.sitting}
          onSaved={done(stopped.readingId)}
          onDirty={onDirty}
        />
      ) : null}
      {!here && readingId ? <Start title={title} running={sitting} isBusy={start.isPending} onStart={begin} /> : null}
      {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
      {!here && sitting && isTooLong(start.error) ? <OpenOther sitting={sitting} /> : null}
      {isEndNeeded ? (
        <SittingTimesForm
          startedAt={here.started_at}
          isBusy={stop.isPending || remove.isPending}
          onDirty={onDirty}
          onSave={(times) => {
            stop.mutate({ ...refOf(here), times }, { onSuccess: done(here.reading_id) });
          }}
        >
          <Discard
            isBusy={remove.isPending}
            onDiscard={() => {
              remove.mutate(refOf(here), {
                onSuccess: () => {
                  stop.reset();
                },
              });
            }}
          />
        </SittingTimesForm>
      ) : null}
    </div>,
  );
}

/** Start and stop the timer on a book, one press each. Nothing but a press stops it. */
export function SittingTimer(props: Readonly<SittingTimerProps>) {
  const running = useRunningSitting();
  // Nothing is offered before it is known whether a timer runs.
  if (running.data) return <Controls {...props} sitting={running.data.sitting ?? null} />;
  return running.isError && props.readingId ? <LoadFailure error={running.error} onRetry={() => void running.refetch()} /> : null;
}
