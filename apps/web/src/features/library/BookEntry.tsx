import { Fragment, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { Badge } from '@/components/ui/badge';
import { Cover } from '@/components/ui/cover';
import { bookTitleId } from '@/features/library-item/focus';
import { Rating } from '@/features/library-item/Rating';
import { ReadingActions } from '@/features/library-item/ReadingActions';
import { WishActions } from '@/features/library-item/WishActions';
import { readingPosition } from '@/features/library-item/wording';
import { shownLanguage } from '@/libs/i18n';

import { finishedOn, type ListName } from './criteria';

const pill = 'text-left whitespace-normal';
/** Non-breaking, so that a Series position never wraps alone. */
const nbsp = '\u{A0}';
const separator = `${nbsp}·${nbsp}`;

/** The Series a book is in, each leading to it. */
function SeriesLinks({ series }: Readonly<{ series: OwnLibraryItem['edition']['series'] }>) {
  return series.map((entry) => (
    <Link
      key={entry.series_id}
      to='/series/$seriesId'
      params={{ seriesId: entry.series_id }}
      className='max-w-full rounded-sm text-sm wrap-anywhere text-muted-foreground underline decoration-border underline-offset-4 outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring max-sm:py-2'
    >
      {[entry.name, entry.label ?? entry.position].filter((part) => part != null && part !== '').join(separator)}
    </Link>
  ));
}

/** The pills and stars of a book: its status, your rating, who has it. */
function Marks({ item, isRatingShown, isGot }: Readonly<{ item: OwnLibraryItem; isRatingShown: boolean; isGot: boolean }>) {
  const { t } = useTranslation(['libraryItem', 'domain']);
  const { reading_status: status, lent: isLent, ownership } = item;
  const rating = isRatingShown ? item.rating : null;
  const isBorrowed = ownership === 'borrowed';
  const isStarted = status !== 'not_started';
  if (![isStarted, Boolean(rating), isLent, isBorrowed, isGot].some(Boolean)) return null;
  return (
    <div className='flex flex-wrap items-center gap-1.5'>
      {isStarted ? (
        <Badge variant={status === 'reading' ? 'primary' : 'neutral'} className={pill}>
          {t(`domain:readingStatus.${status}`)}
        </Badge>
      ) : null}
      {rating ? <Rating rating={rating} /> : null}
      {isLent ? <Badge className={pill}>{t('entry.lent')}</Badge> : null}
      {isBorrowed ? <Badge className={pill}>{t('entry.borrowed')}</Badge> : null}
      {isGot ? (
        <Badge variant='primary' className={pill}>
          {t('entry.inLibrary')}
        </Badge>
      ) : null}
    </div>
  );
}

interface BookEntryProps {
  item: OwnLibraryItem;
  list: ListName;
  /** While the list is sorted by it, so that the order can be read. */
  isFinishDateShown: boolean;
  onOpen: () => void;
  onAct: () => void;
  onGot: () => void;
  onRemoved: () => void;
}

/** One book standing on its shelf, what you know about it written below. */
export function BookEntry({ item, list, isFinishDateShown, onOpen, onAct, onGot, onRemoved }: Readonly<BookEntryProps>) {
  const { t, i18n } = useTranslation(['libraryItem', 'domain']);
  const { edition } = item;
  const finishDay = isFinishDateShown ? finishedOn(item) : '';
  const at = readingPosition(item, t);
  // Just finished here: the stars below take the rating, so none are shown above.
  const [finished, setFinished] = useState(false);
  const authors = edition.authors.map((author) => author.name).join(', ');
  // Paper is what most books are: only the other formats are said.
  const format = edition.format === 'physical' ? [] : [t(`domain:format.${edition.format}`)];
  const details = [...item.tags.map((tag) => tag.name), ...format].join(' · ');
  // A Wishlist entry marked "Got it" stays where it is, as one of your books.
  const isGot = list === 'wishlist' && item.ownership !== 'wishlist';

  return (
    // What takes focus stays clear of the toolbar stuck above.
    <li className='group/entry relative flex min-w-0 flex-col [&_a]:scroll-mt-40 [&_button]:scroll-mt-40'>
      <div className='flex justify-center px-2'>
        {/* The title below is the link to announce; the cover is the same one for a pointer. */}
        <Link to='/books/$editionId' params={{ editionId: edition.id }} onClick={onOpen} tabIndex={-1} aria-hidden>
          <Cover size='shelf' title={edition.title} author={authors} src={edition.cover_url} seed={edition.id} />
        </Link>
      </div>
      {/* The ledge: each book draws its part, and the last one runs it to the end of the shelf. */}
      <div
        aria-hidden
        className='relative -mr-px h-3 bg-linear-to-b from-shelf to-shelf-edge after:absolute after:top-full after:right-px after:left-0 after:h-1.5 after:bg-linear-to-b after:from-shelf-edge/30 after:to-transparent'
      >
        <div className='absolute inset-y-0 left-full hidden w-screen bg-linear-to-b from-shelf to-shelf-edge group-last/entry:block after:absolute after:inset-x-0 after:top-full after:h-1.5 after:bg-linear-to-b after:from-shelf-edge/30 after:to-transparent' />
      </div>
      <div className='flex flex-1 flex-col items-start gap-1 px-2 pt-2.5'>
        <h2 className='max-w-full font-serif text-sm leading-snug font-semibold wrap-anywhere sm:text-lg'>
          <Link
            id={bookTitleId(item.id)}
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            onClick={onOpen}
            className='block rounded-sm outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring'
          >
            {edition.title}
          </Link>
        </h2>
        {edition.authors.length > 0 ? (
          <p className='max-w-full text-sm wrap-anywhere text-muted-foreground sm:-mt-1'>
            {edition.authors.map((author, index) => (
              <Fragment key={author.id}>
                {/* The comma is kept with its name, so that it never starts a line. */}
                <span className='inline-block max-sm:py-1.5'>
                  <Link
                    to='/authors/$authorId'
                    params={{ authorId: author.id }}
                    className='rounded-sm outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring max-sm:py-1.5'
                  >
                    {author.name}
                  </Link>
                  {index < edition.authors.length - 1 ? ',' : null}
                </span>{' '}
              </Fragment>
            ))}
          </p>
        ) : null}
        <SeriesLinks series={edition.series} />
        <Marks item={item} isRatingShown={!finished} isGot={isGot} />
        {finishDay ? (
          <p className='tabular max-w-full text-xs'>
            {t('entry.finishedOn', {
              date: new Intl.DateTimeFormat(shownLanguage(i18n), { dateStyle: 'medium', timeZone: 'UTC' }).format(new Date(finishDay)),
            })}
          </p>
        ) : null}
        {at ? <p className='tabular max-w-full text-xs wrap-anywhere'>{at}</p> : null}
        {details ? <p className='max-w-full text-xs wrap-anywhere text-muted-foreground'>{details}</p> : null}
        <div className='mt-auto pt-1'>
          {list === 'library' ? (
            <ReadingActions
              item={item}
              finished={finished}
              onAct={onAct}
              onFinished={() => {
                setFinished(true);
              }}
            />
          ) : null}
          {!isGot && list === 'wishlist' ? <WishActions item={item} onGot={onGot} onRemoved={onRemoved} /> : null}
        </div>
      </div>
    </li>
  );
}
