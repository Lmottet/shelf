import { Fragment, type ReactNode } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { SpoilerName } from '@/components/base/SpoilerName';
import type { Spoilers } from '@/components/base/spoilers';
import { Badge } from '@/components/ui/badge';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { positionWords } from '@/domain/series/position';
import { useHeard } from '@/features/library-item/heard';
import { Rating } from '@/features/library-item/Rating';
import { readingPosition } from '@/features/library-item/wording';
import { useLanguage } from '@/libs/i18n';
import { formatDay } from '@/utils/format';

import { finishedOn, type ShelfItem } from './criteria';
import { bookTitleId } from './focus';

const pill = 'text-left whitespace-normal';
/** Non-breaking, so that a Series position never wraps alone. */
const nbsp = '\u{A0}';
const separator = `${nbsp}·${nbsp}`;

/** The Series a book is in, each leading to it. */
function SeriesLinks({ series }: Readonly<{ series: Edition['series'] }>) {
  const language = useLanguage();
  return series.map((entry) => (
    <Link
      key={entry.series_id}
      to='/series/$seriesId'
      params={{ seriesId: entry.series_id }}
      className='max-w-full rounded-sm py-0.5 text-sm wrap-anywhere text-muted-foreground underline decoration-border underline-offset-4 focus-ring hover:text-foreground pointer-coarse:py-2'
    >
      {[entry.name, positionWords(entry, language)].filter((part) => part !== '').join(separator)}
    </Link>
  ));
}

/** The pills and stars of a book: its status, your rating, who has it. */
function Marks({ item, isRatingShown, isGot, isTheirs }: Readonly<{ item: ShelfItem; isRatingShown: boolean; isGot: boolean; isTheirs: boolean }>) {
  const { t } = useTranslation(['libraryItem', 'domain']);
  const isHeardElsewhere = useHeard();
  const { reading_status: status, lent: isLent, ownership } = item;
  const rating = isRatingShown ? item.rating : null;
  const isBorrowed = ownership === 'borrowed';
  const isStarted = status !== 'not_started';
  // Yours only: a member's books say what the member did.
  const isHeard = !isTheirs && !isStarted && isHeardElsewhere(item.edition);
  if (![isStarted, isHeard, Boolean(rating), isLent, isBorrowed, isGot].some(Boolean)) return null;
  return (
    <div className='flex flex-wrap items-center gap-1.5'>
      {isStarted ? (
        <Badge variant={status === 'reading' ? 'primary' : 'neutral'} className={pill}>
          {t(readingStatusLabelKey(status))}
        </Badge>
      ) : null}
      {isHeard ? <Badge className={pill}>{t('entry.heard')}</Badge> : null}
      {rating ? <Rating rating={rating} isTheirs={isTheirs} /> : null}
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
  item: ShelfItem;
  /** While the list is sorted by it, so that the order can be read. */
  isFinishDateShown?: boolean;
  onOpen: () => void;
  isRatingShown?: boolean;
  /** Moved to your books during this visit. */
  isGot?: boolean;
  /** A member's book, read-only: it opens with their copy, and the rating is theirs. */
  theirs?: { libraryId: string; spoilers: Spoilers; yours: ReactNode };
  /** What can be done with the book, under what is said of it. */
  children?: ReactNode;
}

/** One book standing on its shelf, what you know about it written below. */
export function BookEntry({
  item,
  isFinishDateShown = false,
  onOpen,
  isRatingShown = true,
  isGot = false,
  theirs,
  children,
}: Readonly<BookEntryProps>) {
  const language = useLanguage();
  const { t } = useTranslation(['libraryItem', 'domain']);
  const { edition } = item;
  const finishDay = isFinishDateShown ? finishedOn(item) : '';
  const at = readingPosition(item, t);
  const authors = authorNames(edition.authors);
  // Paper is what most books are: only the other formats are said.
  const format = edition.format === 'physical' ? [] : [t(`domain:format.${edition.format}`)];
  const details = [
    ...item.tags.map((tag) => ({ key: tag.id, name: <SpoilerName tag={tag} spoilers={theirs?.spoilers} /> })),
    ...format.map((name) => ({ key: name, name })),
  ];
  const search = theirs ? { with: theirs.libraryId } : {};

  return (
    // What takes focus stays clear of the toolbar stuck above.
    <li className='group/entry relative flex min-w-0 flex-col [&_a]:scroll-mt-40 [&_button]:scroll-mt-40'>
      <div className='flex justify-center px-2'>
        {/* The title below is the link to announce; the cover is the same one for a pointer. */}
        <Link to='/books/$editionId' params={{ editionId: edition.id }} search={search} onClick={onOpen} tabIndex={-1} aria-hidden>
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
      <div className='flex flex-col items-start gap-1 px-2 pt-2.5'>
        <h2 className='max-w-full font-serif text-sm leading-snug font-semibold wrap-anywhere sm:text-lg'>
          <Link
            id={bookTitleId(item.id)}
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            search={search}
            onClick={onOpen}
            className='block rounded-sm focus-ring hover:underline pointer-coarse:py-2'
          >
            {edition.title}
          </Link>
        </h2>
        {edition.authors.length > 0 ? (
          <p className='max-w-full text-sm wrap-anywhere text-muted-foreground sm:-mt-1'>
            {edition.authors.map((author, index) => (
              <Fragment key={author.id}>
                {/* The comma is kept with its name, so that it never starts a line. */}
                <span className='inline-block pointer-coarse:py-1.5'>
                  <Link
                    to='/authors/$authorId'
                    params={{ authorId: author.id }}
                    className='rounded-sm py-0.5 focus-ring hover:underline pointer-coarse:py-1.5'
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
        <Marks item={item} isRatingShown={isRatingShown} isGot={isGot} isTheirs={theirs !== undefined} />
        {finishDay ? (
          <p className='tabular max-w-full text-xs'>
            {t('entry.finishedOn', {
              date: formatDay(finishDay, language),
            })}
          </p>
        ) : null}
        {at ? <p className='tabular max-w-full text-xs wrap-anywhere'>{at}</p> : null}
        {details.length > 0 ? (
          <p className='max-w-full text-xs wrap-anywhere text-muted-foreground'>
            {details.map((detail, index) => (
              <Fragment key={detail.key}>
                {index > 0 ? ' · ' : null}
                {detail.name}
              </Fragment>
            ))}
          </p>
        ) : null}
        {theirs?.yours}
        {children ? <div className='pt-1'>{children}</div> : null}
      </div>
    </li>
  );
}
