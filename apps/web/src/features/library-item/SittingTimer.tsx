import { useEffect, useId, useRef, useState, type ReactNode, type SubmitEvent } from 'react';

import { Link } from '@tanstack/react-router';

import { Pause, Play, Square, Timer } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { AskedPosition, ProgressUnit, RunningSitting, Sitting, SittingStop } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { minutesBetween } from '@/domain/library-item/length';
import {
  useChangeSitting,
  usePauseSitting,
  useRemoveSitting,
  useResumeSitting,
  useRunningSitting,
  useStartSitting,
  useStopSitting,
} from '@/domain/library-item/sittings';
import { canStopAtOnce, isOverADayOld, stopRequest, stopState } from '@/domain/library-item/stop';
import { useLanguage } from '@/libs/i18n';
import { toClubTime } from '@/utils/club-time';
import { formatShortDateAndTime, formatShortTime } from '@/utils/format';

import { positionTyped, typedOf, type Typed } from './position';
import { PositionFields } from './PositionFields';
import { SittingTimesForm } from './SittingTimesForm';
import { useMinutesLength } from './wording';

const refOf = (held: RunningSitting) => ({ itemId: held.item_id, readingId: held.reading_id, sittingId: held.id });

/** On a shelf, three books abreast on a phone: the icon alone, so that the menu stays beside it. */
const onShelf = 'max-sm:size-11 max-sm:px-0';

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
  /** Where books stand together: a short line, and Stop alone. */
  isCompact: boolean;
  /** What else stands in the row of buttons. */
  extra?: ReactNode;
}

type ToggleProps = Pick<RunningProps, 'title' | 'isBusy' | 'onPause' | 'onResume'> & { isPaused: boolean };

function Toggle({ isPaused, title, isBusy, onPause, onResume }: Readonly<ToggleProps>) {
  const { t } = useTranslation('libraryItem');
  return (
    <Button
      variant='outline'
      size='sm'
      className='h-9'
      isTouchSized
      disabled={isBusy}
      aria-label={t(isPaused ? 'timer.resumeBook' : 'timer.pauseBook', { title })}
      onClick={isPaused ? onResume : onPause}
    >
      {isPaused ? <Play aria-hidden /> : <Pause aria-hidden />}
      {t(isPaused ? 'timer.resume' : 'timer.pause')}
    </Button>
  );
}

type RunningButtonsProps = Omit<RunningProps, 'sitting'> & { isPaused: boolean };

/** Stop, and Pause or Resume but on a shelf, whose menu holds it. */
function RunningButtons({ isPaused, title, isBusy, isOld, onPause, onResume, onStop, isCompact, extra }: Readonly<RunningButtonsProps>) {
  const { t } = useTranslation('libraryItem');
  if (!onStop && !extra) return null;
  return (
    <div className='flex flex-wrap items-center gap-2'>
      {onStop ? (
        <Button
          size='sm'
          className={isCompact ? onShelf : 'h-9'}
          isTouchSized={!isCompact}
          disabled={isBusy}
          aria-label={t('timer.stopBook', { title })}
          onClick={onStop}
        >
          <Square aria-hidden />
          <span className={isCompact ? 'max-sm:sr-only' : undefined}>{t(isCompact ? 'timer.stopShort' : 'timer.stop')}</span>
        </Button>
      ) : null}
      {onStop && !isOld && !isCompact ? <Toggle isPaused={isPaused} title={title} isBusy={isBusy} onPause={onPause} onResume={onResume} /> : null}
      {extra}
    </div>
  );
}

/** Whether it runs, how long it was read, since when, and what to do with it. */
function Running({ sitting, title, isBusy, isOld, onPause, onResume, onStop, isCompact, extra }: Readonly<RunningProps>) {
  const { t } = useTranslation('libraryItem');
  const language = useLanguage();
  const length = useMinutesLength();
  const now = useNow();
  const { started_at, paused_at, paused_seconds } = sitting;
  const duration = length(minutesBetween(started_at, paused_at ?? now, paused_seconds));
  // The hour alone says since when, but for a timer started another day.
  const isToday = toClubTime(started_at).slice(0, 10) === toClubTime(now).slice(0, 10);
  const since = (isToday ? formatShortTime : formatShortDateAndTime)(started_at, language);
  let line;
  if (paused_at) line = t('timer.paused', { duration });
  else if (isCompact) line = t(isOld ? 'timer.overdue' : 'timer.running', { duration });
  else line = t('timer.runningSince', { duration, time: since });
  return (
    <>
      <p className={isCompact ? 'tabular text-xs font-semibold' : 'tabular text-sm'}>{line}</p>
      <RunningButtons
        isPaused={Boolean(paused_at)}
        title={title}
        isBusy={isBusy}
        isOld={isOld}
        onPause={onPause}
        onResume={onResume}
        onStop={onStop}
        isCompact={isCompact}
        extra={extra}
      />
    </>
  );
}

/** The position a stop asks for, prefilled with what was typed on the page, else with where the book stands. */
function useAsked(asks: AskedPosition | null | undefined, started?: Typed | null) {
  const [typed, setTyped] = useState<Typed | null>(null);
  const values = typed ?? started ?? (asks ? typedOf(asks.unit, asks.current) : { hours: '', count: '' });
  return { values, setTyped, isDirty: typed !== null, position: asks ? positionTyped(asks.unit, values) : null };
}

interface StopFormProps {
  asks: AskedPosition;
  isBusy: boolean;
  /** The end has to be typed too: the timer ran over a day. */
  overdue?: { startedAt: string };
  /** What was typed on the page before Stop was pressed. */
  started?: Typed | null;
  discard: ReactNode;
  onStop: (position: number, times: SittingStop) => void;
  onCancel: () => void;
}

/** Where you are, to stop the timer with. */
function StopForm({ asks, isBusy, overdue, started, discard, onStop, onCancel }: Readonly<StopFormProps>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  const { values, setTyped, isDirty, position } = useAsked(asks, started);
  const [isInvalid, setIsInvalid] = useState(false);

  useDirty(isDirty);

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
      <SittingTimesForm startedAt={overdue.startedAt} isBusy={isBusy} before={fields} onSave={stop}>
        {discard}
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
      <Button type='submit' size='sm' className='h-9' isTouchSized disabled={isBusy}>
        {t('timer.confirmStop')}
      </Button>
      <Button type='button' variant='ghost' className='h-9' isTouchSized disabled={isBusy} onClick={onCancel}>
        {t('cancel')}
      </Button>
      {/* For a timer started by mistake. */}
      {discard}
    </form>
  );
}

interface StoppedProps {
  itemId: string;
  readingId: string;
  sitting: Sitting;
  onSaved: (sitting: Sitting) => void;
  isCompact: boolean;
}

/** How long it ran, and the way to correct it. */
function Stopped({ itemId, readingId, sitting, onSaved, isCompact }: Readonly<StoppedProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const length = useMinutesLength();
  const change = useChangeSitting();
  const [isFixing, setIsFixing] = useState(false);
  return (
    <>
      <div className='flex flex-wrap items-center gap-x-3'>
        <p role='status' className={isCompact ? 'text-xs font-semibold' : 'text-sm font-semibold'}>
          {t('timer.stopped', { duration: length(sitting.read_minutes ?? 0) })}
        </p>
        {isFixing || isCompact ? null : (
          <Button
            variant='link'
            className='px-0'
            isTouchSized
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
        <Button type='button' variant='ghost' className='h-9' isTouchSized disabled={isBusy}>
          {t('timer.discard')}
        </Button>
      }
      title={t('timer.discardTitle')}
      description={t('timer.discardDescription')}
      cancel={t('cancel')}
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
  isCompact: boolean;
}

/** Start, asking first when that stops the timer of another book. */
function Start({ title, running, isBusy, onStart, onAsking, isCompact }: Readonly<StartProps>) {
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
        className={isCompact ? onShelf : 'h-9'}
        isTouchSized={!isCompact}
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
        <Timer aria-hidden />
        <span className={isCompact ? 'max-sm:sr-only' : undefined}>{t(isCompact ? 'timer.short' : 'timer.start')}</span>
      </Button>
      <ConfirmDialog
        isOpen={other !== null}
        onOpenChange={(isOpen) => {
          if (!isOpen) setIsAsking(false);
        }}
        title={t(other?.paused_at ? 'timer.switchPausedTitle' : 'timer.switchTitle')}
        description={t('timer.switchDescription', { title: other?.title ?? '' })}
        cancel={t('cancel')}
        confirm={t('timer.switch')}
        isHarmless
        isBlocked={Boolean(other?.asks) && position === null}
        onConfirm={() => {
          if (other) onStart({ sitting: other, position: position ?? undefined });
        }}
      >
        {other?.asks ? (
          <div className='flex flex-col items-start gap-2'>
            <p className='text-sm font-medium'>{t('timer.where', { title: other.title })}</p>
            <PositionFields unit={other.asks.unit} values={values} onChange={setTyped} />
          </div>
        ) : null}
      </ConfirmDialog>
    </>
  );
}

interface UnfinishedProps {
  sitting: RunningSitting;
  title: string;
  isBusy: boolean;
  /** The API found it too long to end now: its end has to be typed. */
  isRefused: boolean;
  onPause: () => void;
  onResume: () => void;
  onEnd: (request: SittingStop) => void;
  onDiscard: () => void;
  /** Stop was taken back. */
  onCancel: () => void;
  /** Stop was pressed: where the book stands may have moved since the timer was read. */
  onAsking: () => void;
  isCompact: boolean;
  extra?: ReactNode;
  started?: Typed | null;
  /** Says whether the page's own position field stands aside for this one's. */
  onStopping?: (isStopping: boolean) => void;
}

/** The Stop of one timer: what it still asks for, and the presses that move it on. */
function useStop(
  sitting: RunningSitting,
  isRefused: boolean,
  { onEnd, onAsking, onCancel }: Pick<UnfinishedProps, 'onEnd' | 'onAsking' | 'onCancel'>,
) {
  const now = useNow();
  const [pressedAt, setPressedAt] = useState<number | null>(null);
  const state = stopState(sitting, { pressedAt, isRefused, now });
  return {
    state,
    press: () => {
      if (canStopAtOnce(sitting, now)) {
        onEnd({});
        return;
      }
      setPressedAt(Date.now());
      onAsking();
    },
    cancel: () => {
      setPressedAt(null);
      onCancel();
    },
    send: (given: SittingStop) => {
      onEnd(stopRequest(sitting, given, { pressedAt, now: Date.now(), step: state.step }));
    },
  };
}

/** The running or paused timer of this book, and what stopping it asks for. */
function Unfinished({
  sitting,
  title,
  isBusy,
  isRefused,
  onPause,
  onResume,
  onEnd,
  onDiscard,
  onCancel,
  onAsking,
  isCompact,
  extra,
  started,
  onStopping,
}: Readonly<UnfinishedProps>) {
  const { t } = useTranslation('libraryItem');
  const now = useNow();
  const stop = useStop(sitting, isRefused, { onEnd, onAsking, onCancel });
  const { state } = stop;
  const discard = <Discard isBusy={isBusy} onDiscard={onDiscard} />;
  const isStopping = state.step !== 'offered';
  // The dialog has no trigger of its own to give focus back to.
  const openerRef = useRef<HTMLElement | null>(null);
  const press = () => {
    openerRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    stop.press();
  };

  useEffect(() => {
    onStopping?.(isStopping);
    return () => {
      onStopping?.(false);
    };
  }, [isStopping, onStopping]);

  const form = (
    <>
      {state.step !== 'offered' && state.asks ? (
        <StopForm
          asks={state.asks}
          isBusy={isBusy}
          overdue={state.step === 'end' ? { startedAt: sitting.started_at } : undefined}
          started={started}
          discard={discard}
          onCancel={stop.cancel}
          onStop={(position, times) => {
            stop.send({ ...times, position });
          }}
        />
      ) : null}
      {state.step === 'end' && !state.asks ? (
        <SittingTimesForm startedAt={sitting.started_at} isBusy={isBusy} onSave={stop.send}>
          {discard}
        </SittingTimesForm>
      ) : null}
    </>
  );

  return (
    <>
      <Running
        sitting={sitting}
        title={title}
        isBusy={isBusy}
        isOld={isOverADayOld(sitting, now)}
        onPause={onPause}
        onResume={onResume}
        // A shelf asks in a dialog: the button stays under it, for focus to come back to.
        onStop={isStopping && !isCompact ? undefined : press}
        isCompact={isCompact}
        extra={extra}
      />
      {/* A shelf column has no room for a form. */}
      {isCompact ? (
        <Dialog
          open={isStopping}
          onOpenChange={(isOpen) => {
            if (!isOpen) stop.cancel();
          }}
        >
          <DialogContent
            onCloseAutoFocus={(event) => {
              event.preventDefault();
              openerRef.current?.focus();
            }}
          >
            <DialogHeader>
              <DialogTitle>{t('timer.stop')}</DialogTitle>
              <DialogDescription>{title}</DialogDescription>
            </DialogHeader>
            {form}
          </DialogContent>
        </Dialog>
      ) : (
        form
      )}
    </>
  );
}

interface SittingTimerProps {
  itemId: string;
  /** The Reading in progress; without one, a timer can only be stopped. */
  readingId: string | null;
  title: string;
  /** Says where stopping the timer left the book. */
  onStopped?: (at: { unit: ProgressUnit; position: number }) => void;
  /** Drawn around the timer, only when there is something to show. */
  frame?: (content: ReactNode) => ReactNode;
  /** On a shelf: one button, and no form in the column. */
  isCompact?: boolean;
  /** What stands beside the timer's buttons. */
  extra?: ReactNode;
  /** What was typed on the page, which a Stop starts from. */
  started?: Typed | null;
  onStopping?: (isStopping: boolean) => void;
}

function Controls({
  itemId,
  readingId,
  title,
  onStopped,
  frame = (content) => content,
  isCompact = false,
  extra,
  started,
  onStopping,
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
  if (isNothingToShow) return <>{extra ? <div className='flex flex-wrap items-center gap-2'>{extra}</div> : null}</>;

  const begin = (first?: { sitting: RunningSitting; position?: number }) => {
    if (!readingId) return;
    setStopped(null);
    start.mutate({ itemId, readingId, running: first ? { ...refOf(first.sitting), position: first.position } : undefined });
  };
  const done = (of: string) => (saved: Sitting) => {
    setStopped({ readingId: of, sitting: saved });
  };
  // Over a day, it cannot just end now: the end has to be typed.
  const isRefused = overdue !== null && overdue === here?.id;
  const presses = latestPress(start, stop, pause, resume, remove);
  const failure = presses.error;

  const end = (held: RunningSitting, request: SittingStop) => {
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

  const content = frame(
    <div className='flex w-full flex-col items-start gap-2'>
      {here ? (
        <Unfinished
          // A new one for each Sitting: a pressed Stop is not carried over.
          key={here.id}
          sitting={here}
          title={title}
          isBusy={isBusy}
          isRefused={isRefused}
          onPause={() => {
            pause.mutate(refOf(here));
          }}
          onResume={() => {
            resume.mutate(refOf(here));
          }}
          onEnd={(request) => {
            end(here, request);
          }}
          onDiscard={() => {
            remove.mutate(refOf(here));
          }}
          onCancel={presses.reset}
          onAsking={onAsking}
          isCompact={isCompact}
          extra={extra}
          started={started}
          onStopping={onStopping}
        />
      ) : null}
      {!here && stopped ? (
        // A new one for each Sitting: nothing of the last one's form is left open.
        <Stopped
          key={stopped.sitting.id}
          itemId={itemId}
          readingId={stopped.readingId}
          sitting={stopped.sitting}
          isCompact={isCompact}
          onSaved={done(stopped.readingId)}
        />
      ) : null}
      {here ? null : (
        <div className='flex flex-wrap items-center gap-2 empty:hidden'>
          {readingId ? (
            <Start title={title} running={sitting} isBusy={start.isPending} onStart={begin} onAsking={onAsking} isCompact={isCompact} />
          ) : null}
          {extra}
        </div>
      )}
      {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
      {!here && sitting && failure === start.error && isTooLong(failure) ? <OpenOther sitting={sitting} /> : null}
    </div>,
  );
  return <>{content}</>;
}

/** Start, pause and stop the timer on a book. Nothing but a press, or ending the Reading, stops it. */
export function SittingTimer(props: Readonly<SittingTimerProps>) {
  const bare = props.extra ? <div className='flex flex-wrap items-center gap-2'>{props.extra}</div> : null;
  const running = useRunningSitting();
  // Nothing is offered before it is known whether a timer runs.
  let content = bare;
  if (running.data) content = <Controls {...props} sitting={running.data.sitting ?? null} onAsking={() => void running.refetch()} />;
  else if (running.isError && props.readingId) {
    content = (
      <>
        <LoadFailure error={running.error} onRetry={() => void running.refetch()} />
        {bare}
      </>
    );
  }
  return <>{content}</>;
}
