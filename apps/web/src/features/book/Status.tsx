import { useId, useState, type SubmitEvent } from 'react';

import { Play, Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useFillLength } from '@/domain/edition/queries';
import { today } from '@/domain/library-item/item';
import { isLengthUnknown, lengthMaximums, MAX_HOURS, typedLength } from '@/domain/library-item/length';
import { useRating } from '@/domain/library-item/queries';
import { isRecent } from '@/domain/library-item/reading';
import { useChangeReading } from '@/domain/library-item/record';
import { isAtEnd } from '@/features/library-item/position';
import { ProgressForm } from '@/features/library-item/ProgressForm';
import { RatingInput } from '@/features/library-item/Rating';
import { useReadingActions } from '@/features/library-item/ReadingActions';
import { SittingTimer } from '@/features/library-item/SittingTimer';
import { StartReading } from '@/features/library-item/StartReading';
import { readingPosition } from '@/features/library-item/wording';
import { useQuietLines } from '@/libs/quiet-lines';
import { cn } from '@/utils/cn';

import { Failure, field, FormButtons, touch, useEditing } from './Parts';
import { ReadingEntry } from './Readings';
import { useWording } from './wording';

/** A Length skipped when the Reading started, offered again beside the progress, and nowhere else. */
function MissingLength({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const id = useId();
  const { format } = item.edition;
  const { editing, open, close, opener } = useEditing();
  const fill = useFillLength(item.edition.id);
  const [hours, setHours] = useState('');
  const [count, setCount] = useState('');
  const [isInvalid, setIsInvalid] = useState(false);
  useDirty(editing !== null && (hours !== '' || count !== ''));
  if (!editing) {
    const names = { physical: 'pages', ebook: 'chapters', audio: 'duration' } as const;
    return (
      <Button
        ref={opener('length')}
        variant='link'
        className={`px-0 ${touch}`}
        aria-label={t(`addLength.${names[format]}`)}
        onClick={() => {
          open('length');
        }}
      >
        <Plus aria-hidden />
        {t(`short.length.${names[format]}`)}
      </Button>
    );
  }

  const labels = { physical: 'libraryItem:length.pages', ebook: 'libraryItem:length.chapters', audio: 'libraryItem:length.minutes' } as const;

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const isWhole = (typed: string, max: number) => /^\d*$/.test(typed) && Number(typed) <= max;
    const length = typedLength(format, Number(hours), Number(count));
    const isWrong = !length || !isWhole(count, lengthMaximums[format]) || (format === 'audio' && !isWhole(hours, MAX_HOURS));
    setIsInvalid(isWrong);
    if (!isWrong) fill.mutate(length, { onSuccess: close });
  };

  const input = (name: string, label: string, value: string, set: (value: string) => void) => (
    <div className='flex flex-col gap-1.5'>
      <Label htmlFor={`${id}-${name}`}>{label}</Label>
      <Input
        id={`${id}-${name}`}
        inputMode='numeric'
        autoComplete='off'
        className={`tabular w-28 ${field}`}
        value={value}
        onChange={(event) => {
          set(event.target.value.trim());
        }}
      />
    </div>
  );

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-2'>
      <div className='flex flex-wrap items-end gap-2'>
        {format === 'audio' ? input('hours', t('libraryItem:length.hours'), hours, setHours) : null}
        {input('count', t(labels[format]), count, setCount)}
        <FormButtons isBusy={fill.isPending} onCancel={close} />
      </div>
      {isInvalid ? (
        <p role='alert' className='text-sm text-destructive'>
          {t('wholeNumber')}
        </p>
      ) : null}
      <Failure error={fill.error} />
    </form>
  );
}

const focusId = (itemId: string) => `copy-status-${itemId}`;

function Score({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const rate = useRating(item);
  const rating = rate.isPending ? rate.variables : item.rating;
  return (
    <div className='flex flex-col items-start gap-2 max-sm:-ml-2'>
      <RatingInput title={item.edition.title} rating={rating ?? 0} onRate={rate.mutate} />
      <Failure error={rate.error} />
    </div>
  );
}

/** Takes back a Stop: the same Reading goes on. A finished one is resumed from "Actions". */
function Resume({ item, change, onDone }: Readonly<{ item: OwnLibraryItem; change: ReturnType<typeof useChangeReading>; onDone: () => void }>) {
  const { t } = useTranslation('book');
  const { reading_status: status, current_reading: ended } = item;
  if (!ended || status !== 'abandoned') return null;
  return (
    <Button
      size='sm'
      className={touch}
      disabled={change.isPending}
      onClick={() => {
        change.mutate({ readingId: ended.id, change: { finished_on: null } }, { onSuccess: onDone });
      }}
    >
      <Play aria-hidden />
      {t('resume')}
    </Button>
  );
}

/** The status, then where you are and since when, while it is being read. */
function Line({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'domain']);
  const { t: itemT } = useTranslation('libraryItem');
  const { day } = useWording();
  const status = item.reading_status;
  const since = status === 'reading' ? item.current_reading?.started_on : null;
  const at = readingPosition(item, itemT);
  return (
    <p id={focusId(item.id)} tabIndex={-1} className='flex min-h-8 flex-wrap items-center gap-x-3 gap-y-1 rounded-sm focus-ring'>
      <Badge variant={status === 'reading' ? 'primary' : 'neutral'}>{t(readingStatusLabelKey(status))}</Badge>
      {at ? <span className='tabular text-sm'>{at}</span> : null}
      {since ? <span className='text-sm text-muted-foreground'>{t('since', { date: day(since) })}</span> : null}
    </p>
  );
}

function Bar({ percent }: Readonly<{ percent: number | null | undefined }>) {
  return percent == null ? null : (
    <div aria-hidden className='h-1.5 overflow-hidden rounded-full bg-primary-soft'>
      <div className='h-full rounded-full bg-primary' style={{ width: `${percent}%` }} />
    </div>
  );
}

/** Where you are with a book, and the next thing to do. */
function Now({ item, finishedElsewhere }: Readonly<{ item: OwnLibraryItem; finishedElsewhere: boolean }>) {
  const { t: itemT } = useTranslation('libraryItem');
  const [atEnd, setAtEnd] = useState(false);
  const onDirty = useDirty();
  const onTimerDirty = useDirty();
  const change = useChangeReading(item.id);
  const page = {
    keepInPlace: () => undefined,
    takeFocus: () => {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`#${focusId(item.id)}`)?.focus());
    },
  };
  const { isJustFinished, actions } = useReadingActions(item, page, { finishedElsewhere, isStartLead: true });
  const status = item.reading_status;
  const reading = status === 'reading' ? item.current_reading : null;
  const line = <Line item={item} />;
  const stop = (readingId: string) => {
    change.mutate({ readingId, change: { finished_on: today(), outcome: 'abandoned' } }, { onSuccess: page.takeFocus });
  };

  return (
    // A card only while there is progress to log; otherwise a line.
    <div className={reading ? 'flex flex-col gap-3 rounded-2xl border bg-card p-4 shadow-sm' : 'flex flex-col gap-3'}>
      {reading ? (
        <ReadingEntry
          item={item}
          reading={reading}
          summary={line}
          isBusy={change.isPending}
          onStop={() => {
            stop(reading.id);
          }}
        />
      ) : null}
      <Bar percent={reading ? item.progress?.percent : null} />
      <div className={cn('flex flex-wrap gap-x-3 gap-y-2', reading ? 'items-end' : 'items-center')}>
        {reading ? null : line}
        {reading ? (
          <ProgressForm
            item={item}
            readingId={reading.id}
            onDirty={onDirty}
            onSaved={(entry) => {
              setAtEnd(isAtEnd(item.edition, entry));
            }}
          />
        ) : null}
        {/* There before it says anything, so that what it then says is announced. */}
        <p role='status' className='self-center text-sm font-semibold empty:sr-only'>
          {reading && atEnd ? itemT('progress.finished') : null}
        </p>
        {actions}
        {status === 'finished' || status === 'abandoned' ? <StartReading item={item} page={page} again /> : null}
        <Resume item={item} change={change} onDone={page.takeFocus} />
      </div>
      <SittingTimer
        itemId={item.id}
        readingId={reading?.id ?? null}
        title={item.edition.title}
        onDirty={onTimerDirty}
        onStopped={(at) => {
          setAtEnd(isAtEnd(item.edition, at));
        }}
      />
      {reading && isLengthUnknown(item.edition) ? <MissingLength item={item} /> : null}
      <Failure error={change.error} />
      {/* A book just finished takes its rating above. */}
      {isJustFinished || (status === 'not_started' && !item.rating) ? null : <Score item={item} />}
    </div>
  );
}

export function Status({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const line = `finished:${item.current_reading?.id}`;
  const isJustRead = item.reading_status === 'finished' && isRecent(item.current_reading?.finished_on);
  const unsaid = useQuietLines(isJustRead ? [line] : []);
  // Decided on opening: a book finished on this page keeps the line its own button shows.
  const [elsewhere] = useState(() => (unsaid.includes(line) ? item.current_reading?.id : undefined));
  return <Now key={item.current_reading?.id ?? 'none'} item={item} finishedElsewhere={elsewhere === item.current_reading?.id && isJustRead} />;
}
