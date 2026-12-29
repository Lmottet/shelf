import { useEffect, useId, useState, type FocusEvent, type SubmitEvent } from 'react';

import { Check } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Edition, Format, OwnLibraryItem, ProgressEntry } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { MAX_HOURS, splitMinutes } from '@/domain/library-item/length';
import { useLogProgress } from '@/domain/library-item/queries';

/** A book's Format sets what is typed: a page, a chapter, or the time left. */
const units = { physical: 'progress.page', ebook: 'progress.chapter' } as const satisfies Partial<Record<Format, string>>;

interface Typed {
  hours: string;
  count: string;
}

/** Where the book stands, as the fields show it; nothing before the first entry. */
function standing(item: OwnLibraryItem): Typed {
  const { progress } = item;
  if (!progress) return { hours: '', count: '' };
  if (progress.unit !== 'remaining_minutes') return { hours: '', count: String(progress.position) };
  const { hours, minutes } = splitMinutes(progress.position);
  return { hours: String(hours), count: String(minutes) };
}

const isWhole = (typed: string, max: number) => /^\d+$/.test(typed) && Number(typed) <= max;

/** The position the API takes, or nothing when what was typed is no number. */
function positionOf(format: Format, { hours, count }: Typed): number | null {
  if (format !== 'audio') return isWhole(count, Number.MAX_SAFE_INTEGER) ? Number(count) : null;
  if (!hours && !count) return null;
  return isWhole(hours || '0', MAX_HOURS) && isWhole(count || '0', 59) ? Number(hours) * 60 + Number(count) : null;
}

const selectAll = (event: FocusEvent<HTMLInputElement>) => {
  event.target.select();
};

const field = 'tabular h-9 text-base max-sm:h-11';

interface ProgressFormProps {
  item: OwnLibraryItem;
  readingId: string;
  /** Says whether something typed is not saved yet. */
  onDirty: (isDirty: boolean) => void;
  onSaved: (entry: ProgressEntry) => void;
}

/** Whether an entry says the last page or chapter is reached, or no time is left. */
export function isAtEnd(edition: Edition, { unit, position }: ProgressEntry): boolean {
  if (unit === 'remaining_minutes') return position === 0;
  const length = unit === 'page' ? edition.page_count : edition.chapter_count;
  return length != null && position >= length;
}

/** Type where you are and confirm: dated today. */
export function ProgressForm({ item, readingId, onDirty, onSaved }: Readonly<ProgressFormProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const id = useId();
  const log = useLogProgress(item);
  const [typed, setTyped] = useState<Typed | null>(null);
  const [isInvalid, setIsInvalid] = useState(false);
  const [isSaved, setIsSaved] = useState(false);
  const { format, title } = item.edition;
  const values = typed ?? standing(item);
  const held = standing(item);
  const isDirty = typed !== null && (typed.hours !== held.hours || typed.count !== held.count);

  // Said on the button for a moment: with no Length, nothing else may change on screen.
  useEffect(() => {
    if (!isSaved) return;
    const timer = setTimeout(() => {
      setIsSaved(false);
    }, 2000);
    return () => {
      clearTimeout(timer);
    };
  }, [isSaved]);

  useEffect(() => {
    onDirty(isDirty);
    return () => {
      onDirty(false);
    };
  }, [isDirty, onDirty]);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const position = positionOf(format, values);
    setIsInvalid(position === null);
    setIsSaved(false);
    log.reset();
    if (position === null) return;
    log.mutate(
      { readingId, position },
      {
        onSuccess: (entry) => {
          setTyped(null);
          setIsSaved(true);
          onSaved(entry);
        },
      },
    );
  };

  const wanted = format === 'audio' ? 'progress.time' : 'progress.number';
  const invalid = isInvalid ? t(wanted) : null;
  const failure = invalid ?? (log.error ? t(errorMessageKey(log.error)) : null);

  // A chapter's label is the longer one, and its number the shorter.
  const countWidth = format === 'ebook' ? 'w-16 max-[22rem]:w-12 max-[22rem]:px-2 sm:w-20' : 'w-16 sm:w-20';

  /** `unit`, where given, stands after the field in place of the label, which is then only announced. */
  const input = (name: keyof Typed, label: string, className: string, unit?: string) => (
    <span className='flex items-center gap-1.5'>
      <label htmlFor={`${id}-${name}`} className={unit ? 'sr-only' : 'text-xs text-muted-foreground'}>
        {label}
      </label>
      <Input
        id={`${id}-${name}`}
        inputMode='numeric'
        autoComplete='off'
        className={`${field} ${className}`}
        aria-invalid={failure ? true : undefined}
        aria-describedby={failure ? `${id}-error` : undefined}
        value={values[name]}
        onFocus={selectAll}
        onChange={(event) => {
          setTyped({ ...values, [name]: event.target.value.trim() });
          setIsSaved(false);
        }}
      />
      {unit ? (
        <span aria-hidden className='text-xs text-muted-foreground'>
          {unit}
        </span>
      ) : null}
    </span>
  );

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-1'>
      <div className='flex flex-wrap items-center gap-2'>
        {format === 'audio' ? (
          <fieldset className='flex flex-wrap items-center gap-2'>
            <legend className='sr-only'>{t('progress.timeLeft')}</legend>
            {input('hours', t('progress.hours'), 'w-12 sm:w-14', t('progress.hoursUnit'))}
            {input('count', t('progress.minutes'), 'w-12 sm:w-14', t('progress.minutesUnit'))}
          </fieldset>
        ) : (
          input('count', t(units[format]), countWidth)
        )}
        <Button
          type='submit'
          size='sm'
          // Sage once there is something to save: many of these can stand on one screen.
          variant={isDirty ? 'default' : 'outline'}
          className='h-9 max-sm:h-11'
          disabled={log.isPending}
          aria-label={t('progress.saveBook', { title })}
        >
          {isSaved ? <Check aria-hidden /> : null}
          {t(isSaved ? 'progress.done' : 'progress.save')}
        </Button>
      </div>
      {failure ? (
        <div id={`${id}-error`}>
          <ErrorAlert>{failure}</ErrorAlert>
        </div>
      ) : null}
      {/* The position above changes on screen; this says so to who cannot see it. */}
      <p role='status' className='sr-only'>
        {isSaved ? t('progress.saved') : null}
      </p>
    </form>
  );
}
