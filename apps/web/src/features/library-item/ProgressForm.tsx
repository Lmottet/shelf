import { useEffect, useId, useState, type SubmitEvent } from 'react';

import { Check } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, ProgressEntry } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useLogProgress } from '@/domain/library-item/queries';

import { positionTyped, typedOf, unitOf, type Typed } from './position';
import { PositionFields } from './PositionFields';

/** Where the book stands, as the fields show it; nothing before the first entry in its Format's unit. */
const standing = ({ progress, edition }: OwnLibraryItem): Typed =>
  progress?.unit === unitOf[edition.format] ? typedOf(progress.unit, progress.position) : { hours: '', count: '' };

/** Sage once there is something to save: many of these can stand on one screen. */
function SaveButton({ title, isDirty, isSaved, isBusy }: Readonly<{ title: string; isDirty: boolean; isSaved: boolean; isBusy: boolean }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <Button
      type='submit'
      size='sm'
      variant={isDirty ? 'default' : 'outline'}
      className='h-9'
      isTouchSized
      disabled={isBusy || (!isDirty && !isSaved)}
      aria-label={t('progress.saveBook', { title })}
    >
      {isSaved ? <Check aria-hidden /> : null}
      {t(isSaved ? 'progress.done' : 'progress.save')}
    </Button>
  );
}

interface ProgressFormProps {
  item: OwnLibraryItem;
  readingId: string;
  onSaved: (entry: ProgressEntry) => void;
  /** Held by the page where a Stop of the timer starts from what was typed here. */
  draft?: { typed: Typed | null; setTyped: (typed: Typed | null) => void };
  /** Where the form stands open on a page: its button shows once there is something to save. */
  isQuiet?: boolean;
}

/** Type where you are and confirm: dated today. */
export function ProgressForm({ item, readingId, onSaved, draft, isQuiet = false }: Readonly<ProgressFormProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const id = useId();
  const log = useLogProgress(item);
  const [ownTyped, setOwnTyped] = useState<Typed | null>(null);
  const { typed, setTyped } = draft ?? { typed: ownTyped, setTyped: setOwnTyped };
  const [isInvalid, setIsInvalid] = useState(false);
  const [isSaved, setIsSaved] = useState(false);
  const { format, title } = item.edition;
  const unit = unitOf[format];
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

  useDirty(isDirty);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    // Enter on what was not changed logs nothing.
    if (!isDirty) return;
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
        {isQuiet && !isDirty && !isSaved ? null : <SaveButton title={title} isDirty={isDirty} isSaved={isSaved} isBusy={log.isPending} />}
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
