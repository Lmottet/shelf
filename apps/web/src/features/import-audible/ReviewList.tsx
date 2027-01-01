import { useId, type ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import type { AudibleBook } from '@/domain/library-item/audible-import';

import { BookRow, type BookRowProps } from './BookRow';

type Row = Pick<BookRowProps, 'book' | 'known' | 'review' | 'isTaken' | 'isUndated' | 'hasDates'>;

interface ReviewListProps {
  rows: readonly Row[];
  /** The books of the file, looked up or not yet. */
  total: number;
  onTake: (asins: string[], isTaken: boolean) => void;
  onChange: (book: AudibleBook) => void;
  onDates: (asin: string, isKept: boolean) => void;
  onSame: (asin: string, isSame: boolean) => void;
}

/** The books of the export: those to add first, and those with nothing to bring folded away. */
export function ReviewList({ rows, total, onTake, onChange, onDates, onSame }: Readonly<ReviewListProps>) {
  const { t } = useTranslation('importAudible');
  const checkId = useId();
  const open = rows.filter((row) => row.review.state === 'open');
  const done = rows.filter((row) => row.review.state === 'done');
  // One found by its looks, not its ASIN, is left in sight: the User may know better.
  const guessed = done.filter((row) => row.known.suggestion);
  const sure = done.filter((row) => !row.known.suggestion);

  const listed = (which: readonly Row[]) => (
    <ul>
      {which.map((row) => {
        const { asin } = row.book;
        return (
          <BookRow
            key={asin}
            {...row}
            onTake={(isTaken) => {
              onTake([asin], isTaken);
            }}
            onChange={onChange}
            onDates={(isKept) => {
              onDates(asin, isKept);
            }}
            onSame={(isSame) => {
              onSame(asin, isSame);
            }}
          />
        );
      })}
    </ul>
  );
  const ticked = (title: string, which: readonly Row[], note: string) =>
    which.length === 0 ? null : (
      <Group
        title={title}
        note={note}
        isAllTaken={which.every((row) => row.isTaken)}
        onAll={(isTaken) => {
          onTake(
            which.map((row) => row.book.asin),
            isTaken,
          );
        }}
      >
        {listed(which)}
      </Group>
    );

  const bought = open.filter((row) => row.review.note !== 'notBought');
  const other = open.filter((row) => row.review.note === 'notBought');
  return (
    <div className='flex flex-col gap-6'>
      <p className='tabular text-sm text-muted-foreground'>{t('total', { count: total })}</p>
      {ticked(t('toAdd', { count: bought.length }), bought, '')}
      {ticked(t('notBoughtGroup', { count: other.length }), other, t('notBought'))}
      {guessed.length === 0 ? null : (
        <section aria-labelledby={checkId}>
          <h2 id={checkId} className='font-serif text-2xl font-semibold tracking-tight'>
            {t('toCheck', { count: guessed.length })}
          </h2>
          {listed(guessed)}
        </section>
      )}
      {sure.length === 0 ? null : (
        <details>
          <summary className='cursor-pointer rounded-sm touch-link font-serif text-2xl font-semibold tracking-tight focus-ring'>
            {t('there', { count: sure.length })}
          </summary>
          {listed(sure)}
        </details>
      )}
    </div>
  );
}

interface GroupProps {
  title: string;
  note?: string;
  isAllTaken: boolean;
  onAll: (isTaken: boolean) => void;
  children: ReactNode;
}

function Group({ title, note, isAllTaken, onAll, children }: Readonly<GroupProps>) {
  const { t } = useTranslation('importAudible');
  const headingId = useId();
  return (
    <section aria-labelledby={headingId}>
      <div className='flex flex-wrap items-center justify-between gap-2'>
        <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
          {title}
        </h2>
        <Button
          variant='outline'
          size='sm'
          aria-describedby={headingId}
          onClick={() => {
            onAll(!isAllTaken);
          }}
        >
          {t(isAllTaken ? 'selectNone' : 'selectAll')}
        </Button>
      </div>
      {note ? <p className='text-sm text-muted-foreground'>{note}</p> : null}
      {children}
    </section>
  );
}
