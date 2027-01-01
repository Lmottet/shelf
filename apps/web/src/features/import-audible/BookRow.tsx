import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { AudibleBook, KnownBook } from '@/domain/library-item/audible-import';
import { useLanguage } from '@/libs/i18n';
import { formatDay, formatList } from '@/utils/format';

import type { Review } from './review';

interface BookRowProps {
  book: AudibleBook;
  known: KnownBook;
  review: Review;
  isTaken: boolean;
  onTake: (isTaken: boolean) => void;
  onChange: (book: AudibleBook) => void;
  onSame: (isSame: boolean) => void;
}

/** One book of the export: whether to bring it in, and with what. */
export function BookRow({ book, known, review, isTaken, onTake, onChange, onSame }: Readonly<BookRowProps>) {
  const { t } = useTranslation('importAudible');
  const language = useLanguage();
  const id = useId();
  const isDone = review.state === 'done';
  const said = ({ started_on, finished_on }: AudibleBook['passes'][number]) => {
    if (finished_on === undefined) return t('finishedSomeDay');
    const end = formatDay(finished_on, language);
    return started_on === undefined ? t('finished', { end }) : t('between', { start: formatDay(started_on, language), end });
  };

  return (
    <li className='flex gap-3 border-b border-border py-4'>
      <input
        id={id}
        type='checkbox'
        className='mt-1 size-4 shrink-0 accent-primary pointer-coarse:size-6'
        checked={isTaken}
        disabled={isDone}
        onChange={(event) => {
          onTake(event.target.checked);
        }}
      />
      <div className='flex min-w-0 flex-col items-start gap-1.5 text-sm'>
        <label htmlFor={id} className='text-base font-medium wrap-anywhere'>
          {book.title}
        </label>
        <p className='text-muted-foreground'>{formatList(book.authors, language)}</p>
        {review.note ? <p className='text-muted-foreground'>{t(review.note)}</p> : null}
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
            {t('same', { title: known.suggestion.title })}
          </label>
        ) : null}
        {isDone
          ? null
          : book.passes.map((pass) => (
              <p key={`${pass.started_on ?? ''} ${pass.finished_on ?? ''}`} className='tabular'>
                {said(pass)}
              </p>
            ))}
        {!isDone && book.passes.some((pass) => pass.finished_on !== undefined) ? (
          <Button
            variant='link'
            size='xs'
            className='px-0 touch-link'
            aria-label={t('dropDatesOf', { title: book.title })}
            onClick={() => {
              onChange({ ...book, passes: [{}] });
            }}
          >
            {t('dropDates')}
          </Button>
        ) : null}
        {/* A Series is only given to a book new to Hexbound. */}
        {isDone || known.edition || review.isSame
          ? null
          : book.series.map((place) => (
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
            ))}
      </div>
    </li>
  );
}
