import { useState } from 'react';

import { Play, Plus } from 'lucide-react';
import { useFormState } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { useFillLength } from '@/domain/edition/queries';
import { isLengthUnknown } from '@/domain/library-item/length';
import { useRating } from '@/domain/library-item/queries';
import { endedToday, isRecent, resumed } from '@/domain/library-item/reading';
import { useChangeReading } from '@/domain/library-item/record';
import { LengthFields, useLengthForm } from '@/features/library-item/LengthFields';
import type { ActingPage } from '@/features/library-item/page';
import { RatingInput } from '@/features/library-item/Rating';
import { useReadingActions, type ReadingParts } from '@/features/library-item/ReadingActions';
import { StartReading } from '@/features/library-item/StartReading';
import { readingPosition } from '@/features/library-item/wording';
import { useQuietLines } from '@/libs/quiet-lines';
import { cn } from '@/utils/cn';

import { Failure, FormButtons, touch, useEditing } from './Parts';
import { ReadingEntry } from './Readings';
import { useWording } from './wording';

/** A Length skipped when the Reading started, offered again beside the progress, and nowhere else. */
function MissingLength({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation('book');
  const { format } = item.edition;
  const { editing, open, close, opener } = useEditing();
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
  return <NewLength item={item} onClose={close} />;
}

function NewLength({ item, onClose }: Readonly<{ item: OwnLibraryItem; onClose: () => void }>) {
  const { format } = item.edition;
  const fill = useFillLength(item.edition.id);
  const { form, submit } = useLengthForm(format, (length) => {
    if (length) fill.mutate(length, { onSuccess: onClose });
    else onClose();
  });
  const { isDirty } = useFormState({ control: form.control });
  useDirty(isDirty);

  return (
    <FieldMessagesContext value='libraryItem'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)} className='flex flex-col gap-2'>
          <div className='flex flex-wrap items-end gap-2'>
            <LengthFields format={format} form={form} />
            <FormButtons isBusy={fill.isPending} onCancel={onClose} />
          </div>
          <Failure error={fill.error} />
        </form>
      </Form>
    </FieldMessagesContext>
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

/** Takes back an abandon: the same Reading goes on. A finished one is resumed from "Actions". */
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
        change.mutate({ readingId: ended.id, change: resumed }, { onSuccess: onDone });
      }}
    >
      <Play aria-hidden />
      {t('resume')}
    </Button>
  );
}

const isEnded = (status: OwnLibraryItem['reading_status']) => status === 'finished' || status === 'abandoned';

/** The status, then where you are and since when, while it is being read. */
function Line({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'domain']);
  const { t: itemT } = useTranslation('libraryItem');
  const { day } = useWording();
  const status = item.reading_status;
  const since = status === 'reading' ? item.current_reading?.started_on : null;
  const at = readingPosition(item, itemT);
  const ended = isEnded(status) ? item.current_reading?.finished_on : null;
  return (
    <p
      id={focusId(item.id)}
      tabIndex={-1}
      className={cn('flex min-h-8 flex-wrap items-center gap-x-3 gap-y-1 rounded-sm focus-ring', isEnded(status) && 'max-sm:basis-full')}
    >
      <Badge variant={status === 'reading' ? 'primary' : 'neutral'}>{t(readingStatusLabelKey(status))}</Badge>
      {at ? <span className='tabular text-sm'>{at}</span> : null}
      {since ? <span className='text-sm text-muted-foreground'>{t('since', { date: day(since) })}</span> : null}
      {/* Wider, the list of Readings is near enough to say it. */}
      {ended ? <span className='text-sm text-muted-foreground sm:hidden'>{t('on', { date: day(ended) })}</span> : null}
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
  const page = {
    keepInPlace: () => undefined,
    takeFocus: () => {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`#${focusId(item.id)}`)?.focus());
    },
  };
  const { isJustFinished, actions, change } = useReadingActions(item, page, {
    finishedElsewhere,
    arrange: (parts) => <Body item={item} page={page} parts={parts} change={change} isJustFinished={isJustFinished} />,
  });
  return actions;
}

interface BodyProps {
  item: OwnLibraryItem;
  page: ActingPage;
  parts: ReadingParts;
  change: ReturnType<typeof useChangeReading>;
  isJustFinished: boolean;
}

function Body({ item, page, parts, change, isJustFinished }: Readonly<BodyProps>) {
  const status = item.reading_status;
  const reading = status === 'reading' ? item.current_reading : null;
  const line = <Line item={item} />;
  // A book just finished takes its rating above.
  const score = isJustFinished || (status === 'not_started' && !item.rating) ? null : <Score item={item} />;
  const abandon = (readingId: string) => {
    change.mutate({ readingId, change: endedToday('abandoned') }, { onSuccess: page.takeFocus });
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
          onAbandon={() => {
            abandon(reading.id);
          }}
          onFinish={parts.onFinish}
        />
      ) : null}
      <Bar percent={reading ? item.progress?.percent : null} />
      <div className={cn('flex flex-wrap gap-x-3 gap-y-2 *:[[role=status]]:self-center', reading ? 'items-start' : 'items-center')}>
        {reading ? null : line}
        {/* On a phone, a Reading that ended reads status, rating, then what to do next. */}
        {score && isEnded(status) ? <div className='basis-full sm:order-last sm:mt-1'>{score}</div> : null}
        {parts.field}
        {parts.ask}
        {/* With nothing to show, it takes no gap; what it announces stays heard. */}
        <div
          className={cn(
            'flex flex-col items-start gap-1 not-has-[button,input,[role=alert],[role=status]:not(:empty)]:absolute',
            // A book just finished takes its rating in here, above "Read again".
            isEnded(status) && 'max-sm:basis-full',
          )}
        >
          <div className='flex flex-wrap items-center gap-2 empty:hidden'>
            <StartReading item={item} page={page} isLead />
          </div>
          {parts.after}
        </div>
        {status === 'finished' || status === 'abandoned' ? <StartReading item={item} page={page} again /> : null}
        <Resume item={item} change={change} onDone={page.takeFocus} />
        {/* At the end of the field's row where there is room; a timer that says something takes a row of its own. */}
        <div className='empty:hidden has-[p]:w-full @xl:ml-auto'>{parts.timer(parts.finish)}</div>
      </div>
      {reading && isLengthUnknown(item.edition) ? <MissingLength item={item} /> : null}
      {isEnded(status) ? null : score}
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
