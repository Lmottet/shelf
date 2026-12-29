import { useId, useState, type SubmitEvent } from 'react';

import { CircleStop, Play, Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useFillLength } from '@/domain/edition/queries';
import { today } from '@/domain/library-item/item';
import { isLengthUnknown, lengthMaximums, MAX_HOURS, typedLength } from '@/domain/library-item/length';
import { useRating } from '@/domain/library-item/queries';
import { isRecent } from '@/domain/library-item/reading';
import { useChangeReading, useClearRating } from '@/domain/library-item/record';
import { isAtEnd, ProgressForm } from '@/features/library-item/ProgressForm';
import { RatingInput } from '@/features/library-item/Rating';
import { useReadingActions } from '@/features/library-item/ReadingActions';
import { StartReading } from '@/features/library-item/StartReading';
import { readingPosition } from '@/features/library-item/wording';
import { useQuietLines } from '@/libs/quiet-lines';

import { useDirty } from './Dirty';
import { Failure, field, FormButtons, touch, useEditing } from './Parts';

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
  const { t } = useTranslation('book');
  const rate = useRating(item);
  const clear = useClearRating(item.id);
  const rating = rate.isPending ? rate.variables : item.rating;
  return (
    <div className='flex flex-wrap items-center gap-3'>
      <RatingInput
        title={item.edition.title}
        rating={rating ?? 0}
        onRate={(picked) => {
          clear.reset();
          rate.mutate(picked);
        }}
      />
      {item.rating ? (
        <Button
          variant='ghost'
          size='sm'
          className={touch}
          disabled={clear.isPending}
          onClick={() => {
            rate.reset();
            clear.mutate(undefined);
          }}
        >
          {t('clearRating')}
        </Button>
      ) : null}
      <Failure error={rate.error ?? clear.error} />
    </div>
  );
}

/** Clearing the finish date of an ended Reading resumes it. */
function Resume({
  item,
  isJustFinished,
  change,
  onDone,
}: Readonly<{ item: OwnLibraryItem; isJustFinished: boolean; change: ReturnType<typeof useChangeReading>; onDone: () => void }>) {
  const { t } = useTranslation('book');
  const { reading_status: status, current_reading: ended } = item;
  const isStopped = status === 'abandoned';
  if (!ended || !(isStopped || (status === 'finished' && !isJustFinished))) return null;
  return (
    <Button
      variant={isStopped ? 'default' : 'ghost'}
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

/** Where you are with a book, and the next thing to do. */
function Now({ item, finishedElsewhere }: Readonly<{ item: OwnLibraryItem; finishedElsewhere: boolean }>) {
  const { t } = useTranslation(['book', 'libraryItem', 'domain']);
  const { t: itemT } = useTranslation('libraryItem');
  const [atEnd, setAtEnd] = useState(false);
  const onDirty = useDirty();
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
  const at = readingPosition(item, itemT);
  const percent = reading ? item.progress?.percent : null;

  return (
    <div className='flex flex-col gap-3 rounded-2xl border bg-card p-4 shadow-sm sm:p-5'>
      <p id={focusId(item.id)} tabIndex={-1} className='flex flex-wrap items-center gap-2 rounded-sm focus-ring'>
        <Badge variant={status === 'reading' ? 'primary' : 'neutral'}>{t(readingStatusLabelKey(status))}</Badge>
        {at ? <span className='tabular text-sm'>{at}</span> : null}
      </p>
      {percent == null ? null : (
        <div aria-hidden className='h-1.5 overflow-hidden rounded-full bg-primary-soft'>
          <div className='h-full rounded-full bg-primary' style={{ width: `${percent}%` }} />
        </div>
      )}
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
      {reading && isLengthUnknown(item.edition) ? <MissingLength item={item} /> : null}
      <div className='flex flex-wrap items-start gap-2'>
        {/* There before it says anything, so that what it then says is announced. */}
        <p role='status' className='self-center text-sm font-semibold empty:sr-only'>
          {reading && atEnd ? itemT('progress.finished') : null}
        </p>
        {actions}
        {reading ? (
          <Button
            variant='ghost'
            size='sm'
            className={touch}
            disabled={change.isPending}
            onClick={() => {
              change.mutate({ readingId: reading.id, change: { finished_on: today(), outcome: 'abandoned' } }, { onSuccess: page.takeFocus });
            }}
          >
            <CircleStop aria-hidden />
            {t('stop')}
          </Button>
        ) : null}
        {status === 'finished' || status === 'abandoned' ? <StartReading item={item} page={page} again /> : null}
        {/* The same Reading goes on. One just finished here has Undo instead. */}
        <Resume item={item} isJustFinished={isJustFinished} change={change} onDone={page.takeFocus} />
      </div>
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
