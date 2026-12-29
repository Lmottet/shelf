import { Fragment, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem, ProgressEntry } from '@shelf/contract/model';

import { Cover } from '@/components/ui/cover';
import { useReadingActions } from '@/features/library-item/ReadingActions';
import { readingPosition } from '@/features/library-item/wording';

import { ProgressForm } from './ProgressForm';

const titleId = (itemId: string) => `home-book-${itemId}`;

/** Whether an entry says the last page or chapter is reached, or no time is left. */
function isAtEnd(edition: Edition, { unit, position }: ProgressEntry): boolean {
  if (unit === 'remaining_minutes') return position === 0;
  const length = unit === 'page' ? edition.page_count : edition.chapter_count;
  return length != null && position >= length;
}

interface ReadingCardProps {
  item: OwnLibraryItem;
  /** It was finished somewhere else, and not yet said so here. */
  finishedElsewhere: boolean;
  onDirty: (itemId: string, isDirty: boolean) => void;
}

/** A book being read: where you are, the field to say you got further, and Finish. */
export function ReadingCard({ item, finishedElsewhere, onDirty }: Readonly<ReadingCardProps>) {
  const { t } = useTranslation('home');
  const { t: itemT } = useTranslation('libraryItem');
  const { edition } = item;
  const [atEnd, setAtEnd] = useState(false);
  // The page holds the order of its books by itself, so nothing has to be kept in place here.
  const { actions } = useReadingActions(
    item,
    {
      keepInPlace: () => undefined,
      takeFocus: () => document.querySelector<HTMLElement>(`#${titleId(item.id)}`)?.focus(),
    },
    // Away from Save: a quiet line of its own on a phone, at the end of the row on a wider screen.
    {
      finishedElsewhere,
      finishClassName:
        'sm:h-9 max-sm:mt-1 max-sm:border-transparent max-sm:bg-transparent max-sm:px-0 max-sm:text-primary max-sm:underline max-sm:shadow-none',
    },
  );
  const [setDirty] = useState(() => (isDirty: boolean) => {
    onDirty(item.id, isDirty);
  });
  const reading = item.reading_status === 'reading' ? item.current_reading : null;
  const at = readingPosition(item, itemT);
  const percent = reading ? item.progress?.percent : null;
  const authors = edition.authors.map((author) => author.name).join(', ');

  return (
    <li className='flex min-w-0 gap-3 rounded-2xl border bg-card p-3 shadow-sm sm:gap-5 sm:p-5'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link to='/books/$editionId' params={{ editionId: edition.id }} tabIndex={-1} aria-hidden className='self-start'>
        <Cover size='card' title={edition.title} src={edition.cover_url} seed={edition.id} />
      </Link>
      <div className='flex min-w-0 flex-1 flex-col gap-2'>
        <div>
          <h2 className='font-serif text-base leading-snug font-semibold wrap-anywhere sm:text-lg'>
            <Link id={titleId(item.id)} to='/books/$editionId' params={{ editionId: edition.id }} className='rounded-sm focus-ring hover:underline'>
              {edition.title}
            </Link>
          </h2>
          {edition.authors.length > 0 ? (
            <p className='text-sm wrap-anywhere text-muted-foreground' title={authors}>
              {edition.authors.map((author, index) => (
                <Fragment key={author.id}>
                  {index > 0 ? ', ' : null}
                  <Link to='/authors/$authorId' params={{ authorId: author.id }} className='rounded-sm focus-ring hover:underline'>
                    {author.name}
                  </Link>
                </Fragment>
              ))}
            </p>
          ) : null}
        </div>
        {at ? <p className='tabular text-sm wrap-anywhere'>{at}</p> : null}
        {percent == null ? null : (
          <div aria-hidden className='h-1.5 overflow-hidden rounded-full bg-primary-soft'>
            <div className='h-full rounded-full bg-primary' style={{ width: `${percent}%` }} />
          </div>
        )}
        <div className='flex flex-col items-start gap-1 sm:flex-row sm:flex-wrap sm:gap-2'>
          {reading ? (
            <ProgressForm
              item={item}
              readingId={reading.id}
              onDirty={setDirty}
              onSaved={(entry) => {
                setAtEnd(isAtEnd(edition, entry));
              }}
            />
          ) : null}
          {/* Asked, the question and Finish make one line of their own, under Save. */}
          <div className={reading && atEnd ? 'flex w-full flex-wrap items-center gap-x-3' : 'flex flex-col items-start gap-1'}>
            {/* There before it says anything, so that what it then says is announced. */}
            <p role='status' className='text-sm font-semibold empty:sr-only'>
              {reading && atEnd ? t('progress.finished') : null}
            </p>
            {actions}
          </div>
        </div>
      </div>
    </li>
  );
}
