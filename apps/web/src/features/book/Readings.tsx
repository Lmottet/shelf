import { useRef, useState, type ReactNode } from 'react';

import { Check, CircleStop, Ellipsis, History, Pencil, Plus, Timer, Trash2 } from 'lucide-react';
import { useForm, useFormState, type ControllerRenderProps } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Format, Outcome, OwnLibraryItem, ProgressEntry, Reading } from '@shelf/contract/model';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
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
import { positionTyped, unitOf } from '@/features/library-item/position';

import { AskFirst, bare, Failure, field, filled, FormButtons, Section, touch, unlabelled, useEditing } from './Parts';
import { SittingHistory } from './Sittings';
import { useWording } from './wording';

/** What is known of a Reading wherever it is shown: the current one comes with the item. */
type Known = Pick<Reading, 'id' | 'started_on' | 'finished_on' | 'outcome'>;

const isOpen = (reading: Known) => !reading.outcome && !reading.finished_on;

interface ReadingValues {
  from: string;
  to: string;
  outcome: Outcome;
}

/** A past Reading to add, or one to correct. */
function ReadingForm({ item, reading, onClose }: Readonly<{ item: OwnLibraryItem; reading?: Known; onClose: () => void }>) {
  const { t } = useTranslation(['book', 'domain']);
  const add = useAddReading(item.id);
  const change = useChangeReading(item.id);
  const form = useForm<ReadingValues>({
    defaultValues: { from: reading?.started_on ?? '', to: reading?.finished_on ?? '', outcome: reading?.outcome ?? 'finished' },
  });
  const isRunning = reading !== undefined && isOpen(reading);
  const { isDirty } = useFormState({ control: form.control });
  useDirty(isDirty);

  const submit = form.handleSubmit(({ from, to, outcome }) => {
    if (!reading) {
      add.mutate({ outcome, ...(from && { started_on: from }), ...(to && { finished_on: to }) }, { onSuccess: onClose });
      return;
    }
    // With an outcome, a cleared finish date is an unknown one: it does not resume.
    const update = isRunning ? { started_on: from || null } : { started_on: from || null, finished_on: to || null, outcome };
    change.mutate({ readingId: reading.id, change: update }, { onSuccess: onClose });
  });

  return (
    <FieldMessagesContext value='book'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
          <div className='flex flex-wrap items-start gap-3'>
            <Field control={form.control} name='from' label={t('startedOn')} rules={{ deps: 'to' }} className='gap-1.5'>
              {(input) => <Input type='date' max={today()} className={`tabular ${field}`} {...input} />}
            </Field>
            {isRunning ? null : (
              <>
                <Field
                  control={form.control}
                  name='to'
                  label={t('endedOn')}
                  rules={{ validate: (to, { from }) => !from || !to || to >= from || 'endsBefore' }}
                  className='gap-1.5'
                >
                  {(input) => <Input type='date' max={today()} className={`tabular ${field}`} {...input} />}
                </Field>
                <Field control={form.control} name='outcome' label={t('outcome')} className='gap-1.5'>
                  {(input) => (
                    <NativeSelect className={field} {...input}>
                      <NativeSelectOption value='finished'>{t('domain:readingStatus.finished')}</NativeSelectOption>
                      <NativeSelectOption value='abandoned'>{t('domain:readingStatus.abandoned')}</NativeSelectOption>
                    </NativeSelect>
                  )}
                </Field>
              </>
            )}
            <FormButtons isBusy={add.isPending || change.isPending} onCancel={onClose} className={unlabelled} />
          </div>
          <Failure error={add.error ?? change.error} />
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

interface EntryValues {
  on: string;
  hours: string;
  count: string;
}

/** A day and a position, in the unit of the book's Format. */
function EntryForm({
  item,
  reading,
  entry,
  onClose,
}: Readonly<{ item: OwnLibraryItem; reading: Known; entry?: ProgressEntry; onClose: () => void }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const add = useAddEntry(item.id, reading.id);
  const change = useChangeEntry(item.id, reading.id);
  const units: Record<ProgressEntry['unit'], Format> = { page: 'physical', chapter: 'ebook', remaining_minutes: 'audio' };
  const format = entry ? units[entry.unit] : item.edition.format;
  const unit = entry?.unit ?? unitOf[format];
  const held = entry ? splitMinutes(entry.position) : null;
  const shown = format === 'audio' ? held?.minutes : entry?.position;
  const form = useForm<EntryValues>({
    defaultValues: {
      on: entry?.on ?? today(),
      hours: held && format === 'audio' ? String(held.hours) : '',
      count: entry ? String(shown) : '',
    },
  });
  const { isDirty } = useFormState({ control: form.control });
  useDirty(isDirty);
  const label = { physical: 'libraryItem:progress.page', ebook: 'libraryItem:progress.chapter', audio: 'libraryItem:progress.minutes' } as const;

  const submit = form.handleSubmit(({ on, hours, count }) => {
    const position = positionTyped(unit, { hours, count });
    if (position === null) return;
    const saved = { position, ...(on && { on }) };
    if (entry) change.mutate({ entryId: entry.id, change: saved }, { onSuccess: onClose });
    else add.mutate(saved, { onSuccess: onClose });
  });

  const numbers = (input: ControllerRenderProps<EntryValues, 'hours' | 'count'>) => (
    <Input
      inputMode='numeric'
      className={`tabular w-20 ${field}`}
      {...input}
      onChange={(event) => {
        input.onChange(event.target.value.trim());
      }}
    />
  );

  return (
    <FieldMessagesContext value='book'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)} className='flex flex-col gap-2 py-2'>
          <div className='flex flex-wrap items-start gap-3'>
            <Field control={form.control} name='on' label={t('day')} className='gap-1.5'>
              {(input) => <Input type='date' max={today()} className={`tabular ${field}`} {...input} />}
            </Field>
            {format === 'audio' ? (
              <Field control={form.control} name='hours' label={t('libraryItem:progress.hours')} rules={{ deps: 'count' }} className='gap-1.5'>
                {numbers}
              </Field>
            ) : null}
            <Field
              control={form.control}
              name='count'
              label={t(label[format])}
              rules={{
                validate: (count, { hours }) =>
                  positionTyped(unit, { hours, count }) !== null ||
                  (format === 'audio' ? 'libraryItem:progress.time' : 'libraryItem:progress.number'),
              }}
              className='gap-1.5'
            >
              {numbers}
            </Field>
            <FormButtons isBusy={add.isPending || change.isPending} onCancel={onClose} className={unlabelled} />
          </div>
          <Failure error={add.error ?? change.error} />
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

function ProgressHistory({ item, reading }: Readonly<{ item: OwnLibraryItem; reading: Known }>) {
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

/**
 * One Reading: what it says of itself and, behind one button, its progress, its dates and its removal.
 * The one being read is shown by the status card, which adds Stop, and Finish while it has no button.
 */
export function ReadingEntry({
  item,
  reading,
  summary,
  onStop,
  onFinish,
  isBusy = false,
}: Readonly<{ item: OwnLibraryItem; reading: Known; summary: ReactNode; onStop?: () => void; onFinish?: () => void; isBusy?: boolean }>) {
  const { t } = useTranslation('book');
  const { span, outcome } = useWording();
  const remove = useRemoveReading(item.id);
  const { editing, open, close, opener } = useEditing();
  const [isShown, setIsShown] = useState(false);
  const [isTimed, setIsTimed] = useState(false);
  const [isAsking, setIsAsking] = useState(false);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const said = `${outcome(reading)}, ${span(reading.started_on, reading.finished_on, isOpen(reading))}`;
  if (editing) return <ReadingForm item={item} reading={reading} onClose={close} />;
  return (
    <>
      <div className='flex items-start justify-between gap-2'>
        {summary}
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <Button
              ref={(node) => {
                triggerRef.current = node;
                opener(reading.id)(node);
              }}
              variant='ghost'
              size='icon-sm'
              className='-mr-2'
              isTouchSized
              aria-label={t('actionsOn', { reading: said })}
            >
              <Ellipsis aria-hidden />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align='end'>
            <DropdownMenuItem
              onSelect={() => {
                setIsShown(!isShown);
              }}
            >
              <History aria-hidden />
              {t('progress')}
            </DropdownMenuItem>
            <DropdownMenuItem
              onSelect={() => {
                setIsTimed(!isTimed);
              }}
            >
              <Timer aria-hidden />
              {t('sittings')}
            </DropdownMenuItem>
            <DropdownMenuItem
              onSelect={() => {
                open(reading.id);
              }}
            >
              <Pencil aria-hidden />
              {t('correct')}
            </DropdownMenuItem>
            {onFinish ? (
              <DropdownMenuItem disabled={isBusy} onSelect={onFinish}>
                <Check aria-hidden />
                {t('finish')}
              </DropdownMenuItem>
            ) : null}
            {onStop ? (
              <DropdownMenuItem disabled={isBusy} onSelect={onStop}>
                <CircleStop aria-hidden />
                {t('stop')}
              </DropdownMenuItem>
            ) : null}
            <DropdownMenuItem
              variant='destructive'
              onSelect={() => {
                setIsAsking(true);
              }}
            >
              <Trash2 aria-hidden />
              {t('remove')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <ConfirmDialog
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        title={t('removeReadingTitle')}
        description={t('removeReadingDescription', { reading: said })}
        cancel={t('cancel')}
        confirm={t('remove')}
        onConfirm={() => {
          remove.mutate(reading.id);
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          triggerRef.current?.focus();
        }}
      />
      <Failure error={remove.error} />
      {isShown ? <ProgressHistory item={item} reading={reading} /> : null}
      {isTimed ? <SittingHistory item={item} readingId={reading.id} /> : null}
    </>
  );
}

/** Your Readings but the one being read, which the status card holds. */
export function Readings({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation('book');
  const { span, outcome } = useWording();
  const readings = useReadings(item.id);
  const { editing, open, close, opener } = useEditing();
  const past = (readings.data ?? []).filter((reading) => !isOpen(reading));
  // Nothing is offered before it is known whether there is something to show.
  if (readings.isPending) return null;
  const isAdding = editing === 'new';
  const add = (
    <Button
      aria-label={t('addReading')}
      ref={opener('new')}
      variant='ghost'
      size='sm'
      className={past.length > 0 ? `-mr-3 ${touch}` : bare}
      onClick={() => {
        open('new');
      }}
    >
      <Plus aria-hidden />
      {t('short.reading')}
    </Button>
  );
  if (!isAdding && !readings.isError && past.length === 0) return add;

  return (
    <Section title={t('readings')} className={filled} action={isAdding ? null : add}>
      {isAdding ? <ReadingForm item={item} onClose={close} /> : null}
      {readings.isError ? <LoadFailure error={readings.error} onRetry={() => void readings.refetch()} /> : null}
      {past.length > 0 ? (
        <ul className='flex flex-col divide-y'>
          {past.map((reading) => (
            <li key={reading.id} className='flex flex-col gap-2 py-2'>
              <ReadingEntry
                item={item}
                reading={reading}
                summary={
                  <p className='text-sm'>
                    {outcome(reading)}
                    <span className='tabular block text-muted-foreground'>{span(reading.started_on, reading.finished_on, false)}</span>
                  </p>
                }
              />
            </li>
          ))}
        </ul>
      ) : null}
    </Section>
  );
}
