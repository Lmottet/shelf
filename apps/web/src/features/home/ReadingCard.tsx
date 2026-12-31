import { Fragment, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import type { Typed } from '@/features/library-item/position';
import { ProgressForm } from '@/features/library-item/ProgressForm';
import { useReadingActions, type ReadingParts } from '@/features/library-item/ReadingActions';
import { SittingTimer } from '@/features/library-item/SittingTimer';
import { readingPosition } from '@/features/library-item/wording';

const titleId = (itemId: string) => `home-book-${itemId}`;

interface ReadingCardProps {
  item: OwnLibraryItem;
  /** It was finished somewhere else, and not yet said so here. */
  finishedElsewhere: boolean;
}

/** A book being read: where you are, the field to say you got further, then the timer and Finish. */
export function ReadingCard({ item, finishedElsewhere }: Readonly<ReadingCardProps>) {
  // What was typed, which a Stop of the timer starts from.
  const [typed, setTyped] = useState<Typed | null>(null);
  const [isStopping, setIsStopping] = useState(false);
  const page = {
    // The page holds the order of its books by itself, so nothing has to be kept in place here.
    keepInPlace: () => undefined,
    takeFocus: () => document.querySelector<HTMLElement>(`#${titleId(item.id)}`)?.focus(),
  };
  const { actions } = useReadingActions(item, page, {
    finishedElsewhere,
    menu: 'stop',
    arrange: (parts) => <Body item={item} parts={parts} typed={typed} setTyped={setTyped} isStopping={isStopping} setIsStopping={setIsStopping} />,
  });

  return (
    // On a phone the field and the buttons take the whole width, under the cover: beside it they would not fit on one row.
    <li className='grid min-w-0 grid-cols-[auto_minmax(0,1fr)] grid-rows-[auto_1fr] content-start gap-x-3 gap-y-2 rounded-2xl border bg-card p-3 shadow-sm sm:gap-x-5 sm:p-5'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link to='/books/$editionId' params={{ editionId: item.edition.id }} tabIndex={-1} aria-hidden className='self-start sm:row-span-2'>
        <Cover size='card' title={item.edition.title} src={item.edition.cover_url} seed={item.edition.id} />
      </Link>
      {actions}
    </li>
  );
}

interface BodyProps {
  item: OwnLibraryItem;
  parts: ReadingParts;
  typed: Typed | null;
  setTyped: (typed: Typed | null) => void;
  isStopping: boolean;
  setIsStopping: (isStopping: boolean) => void;
}

/** The book and its menu beside the cover, then one position field and one row of buttons. */
function Body({ item, parts, typed, setTyped, isStopping, setIsStopping }: Readonly<BodyProps>) {
  const { t: itemT } = useTranslation('libraryItem');
  const { edition } = item;
  const reading = item.reading_status === 'reading' ? item.current_reading : null;
  const at = readingPosition(item, itemT);
  const percent = reading ? item.progress?.percent : null;
  const authors = authorNames(edition.authors);

  return (
    <>
      <div className='flex min-w-0 flex-col gap-2'>
        <div className='flex items-start gap-1'>
          <div className='min-w-0 flex-1'>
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
          {parts.menu ? <div className='-mt-1 -mr-1 shrink-0'>{parts.menu}</div> : null}
        </div>
        {at ? <p className='tabular text-sm wrap-anywhere'>{at}</p> : null}
        {percent == null ? null : (
          <div aria-hidden className='h-1.5 overflow-hidden rounded-full bg-primary-soft'>
            <div className='h-full rounded-full bg-primary' style={{ width: `${percent}%` }} />
          </div>
        )}
      </div>
      <div className='col-span-2 flex min-w-0 flex-col gap-2 sm:col-span-1 sm:col-start-2'>
        {reading ? (
          // Kept while the Stop asks with its own field, so that one field shows at a time.
          <div hidden={isStopping}>
            <ProgressForm item={item} readingId={reading.id} draft={{ typed, setTyped }} isQuiet onSaved={parts.onPosition} />
          </div>
        ) : null}
        {parts.ask}
        <SittingTimer
          itemId={item.id}
          readingId={reading?.id ?? null}
          title={edition.title}
          started={typed}
          onStopping={setIsStopping}
          extra={parts.finish}
          onStopped={(position) => {
            setTyped(null);
            parts.onPosition(position);
          }}
        />
        {parts.after}
      </div>
    </>
  );
}
