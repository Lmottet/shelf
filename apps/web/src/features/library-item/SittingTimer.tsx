import { useEffect, useId, useState, type ReactNode, type SubmitEvent } from 'react';

import { Link } from '@tanstack/react-router';

import { Pause, Play, Square } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { AskedPosition, ProgressUnit, RunningSitting, Sitting, SittingStop } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import {
  useChangeSitting,
  usePauseSitting,
  useRemoveSitting,
  useResumeSitting,
  useRunningSitting,
  useStartSitting,
  useStopSitting,
} from '@/domain/library-item/sittings';
import { useLanguage } from '@/libs/i18n';
import { formatShortDateAndTime } from '@/utils/format';

import { positionTyped, typedOf, type Typed } from './position';
import { PositionFields } from './PositionFields';
import { SittingTimesForm } from './SittingTimesForm';
import { useSittingLength } from './wording';

const refOf = (held: RunningSitting) => ({ itemId: held.item_id, readingId: held.reading_id, sittingId: held.id });

const isTooLong = (error: unknown) => error instanceof ApiError && error.code === 'sitting_too_long';

/** The longest a Sitting lasts, as the API has it. */
const LONGEST = 24 * 60 * 60 * 1000;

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

interface RunningProps {
  sitting: RunningSitting;
  title: string;
  isBusy: boolean;
  /** Over a day old: it is no longer paused or resumed. */
  isOld: boolean;
  onPause: () => void;
  onResume: () => void;
  /** Absent where Stop has already been pressed. */
  onStop?: () => void;
}

type ToggleProps = Pick<RunningProps, 'title' | 'isBusy' | 'onPause' | 'onResume'> & { isPaused: boolean };

function Toggle({ isPaused, title, isBusy, onPause, onResume }: Readonly<ToggleProps>) {
  const { t } = useTranslation('libraryItem');
  return (
    <Button
      variant='outline'
      size='sm'
      className='h-9 max-sm:h-11'
      disabled={isBusy}
      aria-label={t(isPaused ? 'timer.resumeBook' : 'timer.pauseBook', { title })}
      onClick={isPaused ? onResume : onPause}
    >
      {isPaused ? <Play aria-hidden /> : <Pause aria-hidden />}
      {t(isPaused ? 'timer.resume' : 'timer.pause')}
    </Button>
  );
}

/** Since when the timer runs or is paused, how long it was read, and what to do with it. */
function Running({ sitting, title, isBusy, isOld, onPause, onResume, onStop }: Readonly<RunningProps>) {
  const { t } = useTranslation('libraryItem');
  const language = useLanguage();
  const length = useSittingLength();
  const now = useNow();
  const { started_at, paused_at, paused_seconds } = sitting;
  const read = length(started_at, paused_at ?? now, paused_seconds);
  return (
    <>
      <p className='tabular text-sm'>
        {paused_at
          ? t('timer.pausedSince', { time: formatShortDateAndTime(paused_at, language) })
          : t('timer.since', { time: formatShortDateAndTime(started_at, language) })}{' '}
        · {read}
      </p>
      {onStop ? (
        <div className='flex flex-wrap gap-2'>
          {isOld ? null : <Toggle isPaused={Boolean(paused_at)} title={title} isBusy={isBusy} onPause={onPause} onResume={onResume} />}
          <Button size='sm' className='h-9 max-sm:h-11' disabled={isBusy} aria-label={t('timer.stopBook', { title })} onClick={onStop}>
            <Square aria-hidden />
            {t('timer.stop')}
          </Button>
        </div>
      ) : null}
    </>
  );
}

/** The position a stop asks for, prefilled with where the book stands. */
function useAsked(asks: AskedPosition | null | undefined) {
  const [typed, setTyped] = useState<Typed | null>(null);
  const values = typed ?? (asks ? typedOf(asks.unit, asks.current) : { hours: '', count: '' });
  return { values, setTyped, isDirty: typed !== null, position: asks ? positionTyped(asks.unit, values) : null };
}

interface StopFormProps {
  asks: AskedPosition;
  isBusy: boolean;
  /** The end has to be typed too: the timer ran over a day. */
  overdue?: { startedAt: string; discard: ReactNode };
  onStop: (position: number, times: SittingStop) => void;
  onCancel: () => void;
  onDirty: (isDirty: boolean) => void;
}

/** Where you are, to stop the timer with. */
function StopForm({ asks, isBusy, overdue, onStop, onCancel, onDirty }: Readonly<StopFormProps>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  const { values, setTyped, isDirty, position } = useAsked(asks);
  const [isInvalid, setIsInvalid] = useState(false);

  const [isTimeDirty, setIsTimeDirty] = useState(false);
  const isAnyDirty = isDirty || isTimeDirty;

  useEffect(() => {
    onDirty(isAnyDirty);
    return () => {
      onDirty(false);
    };
  }, [isAnyDirty, onDirty]);

  const stop = (times: SittingStop) => {
    setIsInvalid(position === null);
    if (position !== null) onStop(position, times);
  };
  const fields = (
    <div className='flex flex-col gap-1'>
      <PositionFields unit={asks.unit} values={values} errorId={isInvalid ? `${id}-error` : undefined} onChange={setTyped} />
      {isInvalid ? (
        <p id={`${id}-error`} role='alert' className='text-sm text-destructive'>
          {t(asks.unit === 'remaining_minutes' ? 'progress.time' : 'progress.number')}
        </p>
      ) : null}
    </div>
  );

  if (overdue) {
    return (
      <SittingTimesForm startedAt={overdue.startedAt} isBusy={isBusy} before={fields} onDirty={setIsTimeDirty} onSave={stop}>
        {overdue.discard}
      </SittingTimesForm>
    );
  }
  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    stop({});
  };
  return (
    <form noValidate onSubmit={submit} className='flex flex-wrap items-center gap-2'>
      {fields}
      <Button type='submit' size='sm' className='h-9 max-sm:h-11' disabled={isBusy}>
        {t('timer.confirmStop')}
      </Button>
      <Button type='button' variant='ghost' className='h-9 max-sm:h-11' disabled={isBusy} onClick={onCancel}>
        {t('timer.cancel')}
      </Button>
    </form>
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
          {t('timer.stopped', { duration: length(sitting.started_at, endedAt, sitting.paused_seconds) })}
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
  /** The unfinished timer on another book, if any. */
  running: RunningSitting | null;
  isBusy: boolean;
  /** Reads the other timer again, before asking where its book stands. */
  onAsking: () => void;
  /** `first` is the timer to stop before starting, and where its book then stands. */
  onStart: (first?: { sitting: RunningSitting; position?: number }) => void;
}

/** Start, asking first when that stops the timer of another book. */
function Start({ title, running, isBusy, onStart, onAsking }: Readonly<StartProps>) {
  const { t } = useTranslation('libraryItem');
  const [isAsking, setIsAsking] = useState(false);
  // The timer as last read, not as it was when Start was pressed.
  const other = isAsking ? running : null;
  const { values, setTyped, position } = useAsked(other?.asks);
  return (
    <>
      <Button
        variant='outline'
        size='sm'
        className='h-9 max-sm:h-11'
        disabled={isBusy}
        aria-label={t('timer.startBook', { title })}
        onClick={() => {
          setTyped(null);
          if (running) {
            setIsAsking(true);
            onAsking();
          } else onStart();
        }}
      >
        <Play aria-hidden />
        {t('timer.start')}
      </Button>
      <ConfirmDialog
        isOpen={other !== null}
        onOpenChange={(isOpen) => {
          if (!isOpen) setIsAsking(false);
        }}
        title={t(other?.paused_at ? 'timer.switchPausedTitle' : 'timer.switchTitle')}
        description={t('timer.switchDescription', { title: other?.title ?? '' })}
        cancel={t('timer.cancel')}
        confirm={t('timer.switch')}
        isHarmless
        isBlocked={Boolean(other?.asks) && position === null}
        onConfirm={() => {
          if (other) onStart({ sitting: other, position: position ?? undefined });
        }}
      >
        {other?.asks ? <PositionFields unit={other.asks.unit} values={values} onChange={setTyped} /> : null}
      </ConfirmDialog>
    </>
  );
}

interface UnfinishedProps {
  sitting: RunningSitting;
  title: string;
  isBusy: boolean;
  /** Over a day old: its end has to be typed. */
  isEndNeeded: boolean;
  onPause: () => void;
  onResume: () => void;
  onEnd: (request: SittingStop) => void;
  onDiscard: () => void;
  /** Stop was taken back. */
  onCancel: () => void;
  /** Stop was pressed: where the book stands may have moved since the timer was read. */
  onAsking: () => void;
  onDirty: (isDirty: boolean) => void;
}

/** The running or paused timer of this book, and what stopping it asks for. */
function Unfinished({
  sitting,
  title,
  isBusy,
  isEndNeeded: isRefused,
  onPause,
  onResume,
  onEnd,
  onDiscard,
  onCancel,
  onAsking,
  onDirty,
}: Readonly<UnfinishedProps>) {
  const isOld = useNow() - Date.parse(sitting.started_at) > LONGEST;
  /** When Stop was pressed: the position is still to be given. */
  const [pressedAt, setPressedAt] = useState<number | null>(null);
  const { asks } = sitting;
  // Stop on an old running one asks for its end. A paused one ended when it was paused.
  const isEndDue = isOld && !sitting.paused_at;
  const isEndNeeded = isRefused || (isEndDue && pressedAt !== null);
  const isAsked = pressedAt !== null || isEndNeeded;
  const discard = <Discard isBusy={isBusy} onDiscard={onDiscard} />;

  return (
    <>
      <Running
        sitting={sitting}
        title={title}
        isBusy={isBusy}
        isOld={isOld}
        onPause={onPause}
        onResume={onResume}
        onStop={
          isAsked
            ? undefined
            : () => {
                if (asks || isEndDue) {
                  setPressedAt(Date.now());
                  onAsking();
                } else onEnd({});
              }
        }
      />
      {asks && isAsked ? (
        <StopForm
          asks={asks}
          isBusy={isBusy}
          overdue={isEndNeeded ? { startedAt: sitting.started_at, discard } : undefined}
          onDirty={onDirty}
          onCancel={() => {
            setPressedAt(null);
            onCancel();
          }}
          onStop={(position, times) => {
            // Sent as how long ago, which a wrong clock on this device cannot spoil. A paused one ended already.
            const isLate = pressedAt !== null && !isEndNeeded && !sitting.paused_at;
            const ago = isLate ? Math.round((Date.now() - pressedAt) / 1000) : 0;
            onEnd({ ...times, position, ...(ago > 0 && { ended_seconds_ago: ago }) });
          }}
        />
      ) : null}
      {!asks && isEndNeeded ? (
        <SittingTimesForm startedAt={sitting.started_at} isBusy={isBusy} onDirty={onDirty} onSave={onEnd}>
          {discard}
        </SittingTimesForm>
      ) : null}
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
  /** Says where stopping the timer left the book. */
  onStopped?: (at: { unit: ProgressUnit; position: number }) => void;
  /** Drawn around the timer, only when there is something to show. */
  frame?: (content: ReactNode) => ReactNode;
}

function Controls({
  itemId,
  readingId,
  title,
  onDirty,
  onStopped,
  frame = (content) => content,
  sitting,
  onAsking,
}: Readonly<SittingTimerProps & { sitting: RunningSitting | null; onAsking: () => void }>): ReactNode {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const start = useStartSitting();
  const stop = useStopSitting();
  const pause = usePauseSitting();
  const resume = useResumeSitting();
  const remove = useRemoveSitting();
  const [stopped, setStopped] = useState<{ readingId: string; sitting: Sitting } | null>(null);
  /** The timer found to be over a day old: it stays so while its end is tried. */
  const [overdue, setOverdue] = useState<string | null>(null);

  const here = sitting?.item_id === itemId ? sitting : null;
  const isNothingToShow = [here, readingId, stopped].every((held) => !held);
  if (isNothingToShow) return null;

  const forget = () => {
    start.reset();
    stop.reset();
    pause.reset();
    resume.reset();
  };
  const begin = (first?: { sitting: RunningSitting; position?: number }) => {
    if (!readingId) return;
    setStopped(null);
    forget();
    start.mutate({ itemId, readingId, running: first ? { ...refOf(first.sitting), position: first.position } : undefined });
  };
  const done = (of: string) => (saved: Sitting) => {
    setStopped({ readingId: of, sitting: saved });
  };
  // Over a day, it cannot just end now: the end has to be typed.
  const isEndNeeded = overdue !== null && overdue === here?.id;
  const failure = start.error ?? stop.error ?? pause.error ?? resume.error ?? remove.error;

  const end = (held: RunningSitting, request: SittingStop) => {
    forget();
    stop.mutate(
      { ...refOf(held), stop: request },
      {
        onSuccess: (saved) => {
          done(held.reading_id)(saved);
          if (held.asks && request.position != null) onStopped?.({ unit: held.asks.unit, position: request.position });
        },
        onError: (error) => {
          if (isTooLong(error)) setOverdue(held.id);
        },
      },
    );
  };
  const isBusy = [stop, pause, resume, remove].some((write) => write.isPending);

  return frame(
    <div className='flex w-full flex-col items-start gap-2'>
      {here ? (
        <Unfinished
          // A new one for each Sitting: a pressed Stop is not carried over.
          key={here.id}
          sitting={here}
          title={title}
          isBusy={isBusy}
          isEndNeeded={isEndNeeded}
          onPause={() => {
            forget();
            pause.mutate(refOf(here));
          }}
          onResume={() => {
            forget();
            resume.mutate(refOf(here));
          }}
          onEnd={(request) => {
            end(here, request);
          }}
          onDiscard={() => {
            remove.mutate(refOf(here), {
              onSuccess: () => {
                stop.reset();
              },
            });
          }}
          onCancel={() => {
            stop.reset();
          }}
          onAsking={onAsking}
          onDirty={onDirty}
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
      {!here && readingId ? <Start title={title} running={sitting} isBusy={start.isPending} onStart={begin} onAsking={onAsking} /> : null}
      {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
      {!here && sitting && isTooLong(start.error) ? <OpenOther sitting={sitting} /> : null}
    </div>,
  );
}

/** Start, pause and stop the timer on a book. Nothing but a press, or ending the Reading, stops it. */
export function SittingTimer(props: Readonly<SittingTimerProps>) {
  const running = useRunningSitting();
  // Nothing is offered before it is known whether a timer runs.
  if (running.data) return <Controls {...props} sitting={running.data.sitting ?? null} onAsking={() => void running.refetch()} />;
  return running.isError && props.readingId ? <LoadFailure error={running.error} onRetry={() => void running.refetch()} /> : null;
}
