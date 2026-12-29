import { useId, useState, type Ref, type SubmitEvent } from 'react';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Format, Outcome, OwnLibraryItem, ProgressEntry, Reading } from '@shelf/contract/model';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { today } from '@/domain/library-item/item';
import { splitMinutes } from '@/domain/library-item/length';
import {
  useAddEntry,
  useAddReading,
  useChangeEntry,
  useChangeReading,
  useProgressEntries,
  useReadings,
  useRemoveEntry,
  useRemoveReading,
} from '@/domain/library-item/record';

import { useDirty } from './Dirty';
import { AskFirst, DayField, Failure, field, FormButtons, Section, textLink, touch, useEditing } from './Parts';
import { useWording } from './wording';

const isOpen = (reading: Reading) => !reading.outcome && !reading.finished_on;

/** A past Reading to add, or one to correct. */
function ReadingForm({ item, reading, onClose }: Readonly<{ item: OwnLibraryItem; reading?: Reading; onClose: () => void }>) {
  const { t } = useTranslation(['book', 'domain']);
  const id = useId();
  const add = useAddReading(item.id);
  const change = useChangeReading(item.id);
  const [from, setFrom] = useState(reading?.started_on ?? '');
  const [to, setTo] = useState(reading?.finished_on ?? '');
  const [outcome, setOutcome] = useState<Outcome>(reading?.outcome ?? 'finished');
  const [isWrong, setIsWrong] = useState(false);
  const isRunning = reading !== undefined && isOpen(reading);
  useDirty(from !== (reading?.started_on ?? '') || to !== (reading?.finished_on ?? '') || outcome !== (reading?.outcome ?? 'finished'));

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const isBackwards = from !== '' && to !== '' && to < from;
    setIsWrong(isBackwards);
    if (isBackwards) return;
    if (!reading) {
      add.mutate({ outcome, ...(from && { started_on: from }), ...(to && { finished_on: to }) }, { onSuccess: onClose });
      return;
    }
    // With an outcome, a cleared finish date is an unknown one: it does not resume.
    const update = isRunning ? { started_on: from || null } : { started_on: from || null, finished_on: to || null, outcome };
    change.mutate({ readingId: reading.id, change: update }, { onSuccess: onClose });
  };

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
      <div className='flex flex-wrap items-end gap-3'>
        <DayField label={t('startedOn')} value={from} onChange={setFrom} />
        {isRunning ? null : (
          <>
            <DayField label={t('endedOn')} value={to} onChange={setTo} />
            <div className='flex flex-col gap-1.5'>
              <Label htmlFor={`${id}-outcome`}>{t('outcome')}</Label>
              <NativeSelect
                id={`${id}-outcome`}
                className={field}
                value={outcome}
                onChange={(event) => {
                  setOutcome(event.target.value as Outcome);
                }}
              >
                <NativeSelectOption value='finished'>{t('domain:readingStatus.finished')}</NativeSelectOption>
                <NativeSelectOption value='abandoned'>{t('domain:readingStatus.abandoned')}</NativeSelectOption>
              </NativeSelect>
            </div>
          </>
        )}
        <FormButtons isBusy={add.isPending || change.isPending} onCancel={onClose} />
      </div>
      {isWrong ? (
        <p role='alert' className='text-sm text-destructive'>
          {t('endsBefore')}
        </p>
      ) : null}
      <Failure error={add.error ?? change.error} />
    </form>
  );
}

/** A day and a position, in the unit of the book's Format. */
function EntryForm({
  item,
  reading,
  entry,
  onClose,
}: Readonly<{ item: OwnLibraryItem; reading: Reading; entry?: ProgressEntry; onClose: () => void }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const id = useId();
  const add = useAddEntry(item.id, reading.id);
  const change = useChangeEntry(item.id, reading.id);
  const units: Record<ProgressEntry['unit'], Format> = { page: 'physical', chapter: 'ebook', remaining_minutes: 'audio' };
  const format = entry ? units[entry.unit] : item.edition.format;
  const held = entry ? splitMinutes(entry.position) : null;
  const shown = format === 'audio' ? held?.minutes : entry?.position;
  const before = {
    on: entry?.on ?? today(),
    hours: held && format === 'audio' ? String(held.hours) : '',
    count: entry ? String(shown) : '',
  };
  const [on, setOn] = useState(before.on);
  const [hours, setHours] = useState(before.hours);
  const [count, setCount] = useState(before.count);
  const [isWrong, setIsWrong] = useState(false);
  useDirty(on !== before.on || hours !== before.hours || count !== before.count);
  const label = { physical: 'libraryItem:progress.page', ebook: 'libraryItem:progress.chapter', audio: 'libraryItem:progress.minutes' } as const;

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const whole = /^\d+$/;
    const isUnreadable = !whole.test(count || (format === 'audio' && hours ? '0' : '')) || (hours !== '' && !whole.test(hours));
    setIsWrong(isUnreadable);
    if (isUnreadable) return;
    const position = (format === 'audio' ? Number(hours) * 60 : 0) + Number(count);
    const saved = { position, ...(on && { on }) };
    if (entry) change.mutate({ entryId: entry.id, change: saved }, { onSuccess: onClose });
    else add.mutate(saved, { onSuccess: onClose });
  };

  const input = (name: string, text: string, value: string, set: (value: string) => void) => (
    <div className='flex flex-col gap-1.5'>
      <Label htmlFor={`${id}-${name}`}>{text}</Label>
      <Input
        id={`${id}-${name}`}
        inputMode='numeric'
        className={`tabular w-20 ${field}`}
        value={value}
        onChange={(event) => {
          set(event.target.value.trim());
        }}
      />
    </div>
  );

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-2 py-2'>
      <div className='flex flex-wrap items-end gap-3'>
        <DayField label={t('day')} value={on} onChange={setOn} />
        {format === 'audio' ? input('hours', t('libraryItem:progress.hours'), hours, setHours) : null}
        {input('count', t(label[format]), count, setCount)}
        <FormButtons isBusy={add.isPending || change.isPending} onCancel={onClose} />
      </div>
      {isWrong ? (
        <p role='alert' className='text-sm text-destructive'>
          {t('wholeNumber')}
        </p>
      ) : null}
      <Failure error={add.error ?? change.error} />
    </form>
  );
}

function History({ item, reading }: Readonly<{ item: OwnLibraryItem; reading: Reading }>) {
  const { t } = useTranslation('book');
  const { day, position } = useWording();
  const entries = useProgressEntries(item.id, reading.id);
  const remove = useRemoveEntry(item.id, reading.id);
  const { editing, open, close, opener } = useEditing();
  if (!entries.data) return entries.isError ? <LoadFailure error={entries.error} onRetry={() => void entries.refetch()} /> : <Loading />;

  return (
    <div className='flex flex-col items-start gap-1 rounded-lg bg-secondary px-4 py-2'>
      {entries.data.length === 0 ? <p className='py-2 text-sm text-muted-foreground'>{t('noProgress')}</p> : null}
      <ul className='w-full'>
        {entries.data.map((entry) => {
          const said = `${day(entry.on)} · ${position(entry)}`;
          return (
            <li key={entry.id}>
              {editing === entry.id ? (
                <EntryForm item={item} reading={reading} entry={entry} onClose={close} />
              ) : (
                <div className='flex flex-wrap items-center justify-between gap-2'>
                  <span className='tabular text-sm'>{said}</span>
                  <span className='flex gap-1'>
                    <Button
                      ref={opener(entry.id)}
                      variant='ghost'
                      size='sm'
                      className={touch}
                      aria-label={t('correctEntry', { entry: said })}
                      onClick={() => {
                        open(entry.id);
                      }}
                    >
                      {t('correct')}
                    </Button>
                    <AskFirst
                      label={t('remove')}
                      name={t('removeEntry', { entry: said })}
                      title={t('removeEntryTitle')}
                      description={said}
                      confirm={t('remove')}
                      isBusy={remove.isPending}
                      onConfirm={() => {
                        remove.mutate(entry.id);
                      }}
                    />
                  </span>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      {editing !== 'new' && isOpen(reading) ? (
        <Button
          aria-label={t('addEntry')}
          ref={opener('new')}
          variant='ghost'
          size='sm'
          className={touch}
          onClick={() => {
            open('new');
          }}
        >
          <Plus aria-hidden />
          {t('short.entry')}
        </Button>
      ) : null}
      {editing === 'new' ? <EntryForm item={item} reading={reading} onClose={close} /> : null}
      <Failure error={remove.error} />
    </div>
  );
}

function ReadingLine({
  item,
  reading,
  onCorrect,
  correctRef,
}: Readonly<{ item: OwnLibraryItem; reading: Reading; onCorrect: () => void; correctRef: Ref<HTMLButtonElement> }>) {
  const { t } = useTranslation('book');
  const { span, outcome } = useWording();
  const remove = useRemoveReading(item.id);
  const [isShown, setIsShown] = useState(false);
  const dates = span(reading.started_on, reading.finished_on, isOpen(reading));
  const said = `${outcome(reading)}, ${dates}`;
  return (
    <>
      <div className='flex flex-wrap items-center justify-between gap-2'>
        <p className='text-sm'>
          {outcome(reading)}
          <span className='tabular block text-muted-foreground'>{dates}</span>
        </p>
        <div className='flex flex-wrap items-center gap-1 max-sm:-ml-2 sm:-mr-3'>
          <button
            type='button'
            className={`${textLink} cursor-pointer px-2 text-sm max-sm:py-3`}
            aria-expanded={isShown}
            aria-label={t('progressOf', { reading: said })}
            onClick={() => {
              setIsShown(!isShown);
            }}
          >
            {t('progress')}
          </button>
          <Button
            ref={correctRef}
            variant='ghost'
            size='sm'
            className={touch}
            aria-label={t('correctReading', { reading: said })}
            onClick={onCorrect}
          >
            {t('correct')}
          </Button>
          <AskFirst
            label={t('remove')}
            name={t('removeReading', { reading: said })}
            title={t('removeReadingTitle')}
            description={t('removeReadingDescription', { reading: said })}
            confirm={t('remove')}
            isBusy={remove.isPending}
            onConfirm={() => {
              remove.mutate(reading.id);
            }}
          />
        </div>
      </div>
      <Failure error={remove.error} />
      {isShown ? <History item={item} reading={reading} /> : null}
    </>
  );
}

export function Readings({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation('book');
  const readings = useReadings(item.id);
  const { editing, open, close, opener } = useEditing();

  let list = null;
  if (readings.isError) list = <LoadFailure error={readings.error} onRetry={() => void readings.refetch()} />;
  else if (readings.isPending) list = <Loading />;
  else if (readings.data.length > 0) {
    list = (
      <ul className='flex flex-col divide-y'>
        {readings.data.map((reading) => (
          <li key={reading.id} className='flex flex-col gap-2 py-2'>
            {editing === reading.id ? (
              <ReadingForm item={item} reading={reading} onClose={close} />
            ) : (
              <ReadingLine
                correctRef={opener(reading.id)}
                item={item}
                reading={reading}
                onCorrect={() => {
                  open(reading.id);
                }}
              />
            )}
          </li>
        ))}
      </ul>
    );
  }

  return (
    <Section
      title={t('readings')}
      action={
        editing === 'new' ? null : (
          <Button
            aria-label={t('addReading')}
            ref={opener('new')}
            variant='ghost'
            size='sm'
            className={`-mr-3 ${touch}`}
            onClick={() => {
              open('new');
            }}
          >
            <Plus aria-hidden />
            {t('short.reading')}
          </Button>
        )
      }
    >
      {editing === 'new' ? <ReadingForm item={item} onClose={close} /> : null}
      {list}
    </Section>
  );
}
