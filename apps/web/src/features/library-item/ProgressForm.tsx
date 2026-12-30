import { useEffect, useId, useState, type SubmitEvent } from 'react';

import { Check } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Format, OwnLibraryItem, ProgressEntry, ProgressUnit } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useLogProgress } from '@/domain/library-item/queries';

import { positionTyped, typedOf, type Typed } from './position';
import { PositionFields } from './PositionFields';

/** The unit a book's Format is logged in. */
const units = { physical: 'page', ebook: 'chapter', audio: 'remaining_minutes' } as const satisfies Record<Format, ProgressUnit>;

/** Where the book stands, as the fields show it; nothing before the first entry in its Format's unit. */
const standing = ({ progress, edition }: OwnLibraryItem): Typed =>
  progress?.unit === units[edition.format] ? typedOf(progress.unit, progress.position) : { hours: '', count: '' };

interface ProgressFormProps {
  item: OwnLibraryItem;
  readingId: string;
  /** Says whether something typed is not saved yet. */
  onDirty: (isDirty: boolean) => void;
  onSaved: (entry: ProgressEntry) => void;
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
  const unit = units[format];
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
    const position = positionTyped(unit, values);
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

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-1'>
      <div className='flex flex-wrap items-center gap-2'>
        <PositionFields
          unit={unit}
          values={values}
          errorId={failure ? `${id}-error` : undefined}
          onChange={(next) => {
            setTyped(next);
            setIsSaved(false);
          }}
        />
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
