import { useId } from 'react';

import { Check, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { AudibleBook, KnownBook } from '@/domain/library-item/audible-import';
import { useMinutesLength } from '@/features/library-item/wording';
import { useLanguage } from '@/libs/i18n';
import { formatDay, formatList } from '@/utils/format';

import type { Review } from './review';

export interface BookRowProps {
  book: AudibleBook;
  known: KnownBook;
  review: Review;
  isTaken: boolean;
  isUndated: boolean;
  /** Whether the file dates any of its listens, taken off or not. */
  hasDates: boolean;
  onTake: (isTaken: boolean) => void;
  onChange: (book: AudibleBook) => void;
  onDates: (isKept: boolean) => void;
  onSame: (isSame: boolean) => void;
}

/** One book of the export: whether to bring it in, and with what. */
export function BookRow({ book, known, review, isTaken, isUndated, hasDates, onTake, onChange, onDates, onSame }: Readonly<BookRowProps>) {
  const { t } = useTranslation('importAudible');
  const language = useLanguage();
  const id = useId();
  const time = useMinutesLength();
  const isDone = review.state === 'done';
  // A new Edition takes the Authors given here; one already there keeps its own.
  const isNew = !isDone && !known.edition && !review.isSame;
  const facts = ({ title, authors, duration_minutes: minutes }: NonNullable<KnownBook['suggestion']>) => {
    const names = formatList(
      authors.map((author) => author.name),
      language,
    );
    return [title, names, minutes == null ? null : time(minutes)].filter(Boolean).join(' · ');
  };
  const said = ({ started_on, finished_on }: AudibleBook['passes'][number]) => {
    if (finished_on === undefined) return t('finishedSomeDay');
    const end = formatDay(finished_on, language);
    return started_on === undefined ? t('finished', { end }) : t('between', { start: formatDay(started_on, language), end });
  };

  return (
    <li className='flex gap-3 border-b border-border py-4'>
      {isDone ? (
        <Check aria-hidden className='mt-1 size-4 shrink-0 text-primary pointer-coarse:size-6' />
      ) : (
        <input
          id={id}
          type='checkbox'
          className='mt-1 size-4 shrink-0 accent-primary pointer-coarse:size-6'
          checked={isTaken}
          onChange={(event) => {
            onTake(event.target.checked);
          }}
        />
      )}
      <div className='flex min-w-0 flex-col items-start gap-1.5 text-sm'>
        {isDone ? (
          <p className='text-base font-medium wrap-anywhere'>{book.title}</p>
        ) : (
          <label htmlFor={id} className='text-base font-medium wrap-anywhere'>
            {book.title}
          </label>
        )}
        <Authors book={book} isEditable={isNew} onChange={onChange} />
        {/* Said once for all of them, over their list. */}
        {review.note && review.note !== 'notBought' ? <p className='text-muted-foreground'>{t(review.note)}</p> : null}
        {known.suggestion ? (
          <label className='flex items-center gap-2'>
            <input
              type='checkbox'
              className='size-4 accent-primary'
              checked={review.isSame}
              onChange={(event) => {
                onSame(event.target.checked);
              }}
            />
            <span className='wrap-anywhere'>{t('same', { facts: facts(known.suggestion) })}</span>
          </label>
        ) : null}
        {isDone
          ? null
          : book.passes.map((pass) => (
              <p key={`${pass.started_on ?? ''} ${pass.finished_on ?? ''}`} className='tabular'>
                {said(pass)}
              </p>
            ))}
        {!isDone && hasDates ? (
          <Button
            variant='link'
            size='xs'
            className='px-0 touch-link'
            aria-label={t(isUndated ? 'putDatesOf' : 'dropDatesOf', { title: book.title })}
            onClick={() => {
              onDates(isUndated);
            }}
          >
            {t(isUndated ? 'putDates' : 'dropDates')}
          </Button>
        ) : null}
        {isNew ? <Positions book={book} onChange={onChange} /> : null}
      </div>
    </li>
  );
}

type EditedProps = Pick<BookRowProps, 'book' | 'onChange'>;

/** A narrator or an illustrator the file lists as an Author can be taken off a new book. */
function Authors({ book, isEditable, onChange }: Readonly<EditedProps & { isEditable: boolean }>) {
  const { t } = useTranslation('importAudible');
  const language = useLanguage();
  if (!isEditable || book.authors.length < 2) return <p className='text-muted-foreground'>{formatList(book.authors, language)}</p>;
  return (
    <ul className='flex flex-wrap gap-x-3 gap-y-1 text-muted-foreground'>
      {book.authors.map((name) => (
        <li key={name} className='flex items-center gap-1'>
          <span className='wrap-anywhere'>{name}</span>
          <Button
            variant='ghost'
            size='icon-xs'
            aria-label={t('removeAuthor', { name, title: book.title })}
            onClick={() => {
              onChange({ ...book, authors: book.authors.filter((other) => other !== name) });
            }}
          >
            <X aria-hidden />
          </Button>
        </li>
      ))}
    </ul>
  );
}

/** A Series is only given to a book new to Hexbound: its number in each. */
function Positions({ book, onChange }: Readonly<EditedProps>) {
  const { t } = useTranslation('importAudible');
  return book.series.map((place) => (
    <label key={place.name} className='flex items-center gap-2'>
      <span className='wrap-anywhere'>{t('position', { name: place.name })}</span>
      <Input
        className='tabular h-8 w-16 shrink-0'
        inputMode='decimal'
        maxLength={7}
        aria-label={t('positionOf', { title: book.title, name: place.name })}
        value={place.position}
        onChange={(event) => {
          const position = event.target.value.replace(',', '.');
          onChange({ ...book, series: book.series.map((other) => (other.name === place.name ? { ...other, position } : other)) });
        }}
      />
    </label>
  ));
}
