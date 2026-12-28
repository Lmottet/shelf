import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { Badge } from '@/components/ui/badge';
import { Cover } from '@/components/ui/cover';

import { position } from './items';
import { Rating } from './Rating';
import { ReadingActions } from './ReadingActions';
import { WishActions } from './WishActions';

/** Where you are with a book; nothing for one not started. */
export function useStatusText() {
  const { t } = useTranslation(['library', 'domain']);
  return (item: OwnLibraryItem): string | null => {
    if (item.reading_status === 'not_started') return null;
    const status = t(`domain:readingStatus.${item.reading_status}`);
    const at = item.reading_status === 'reading' ? position(item, t) : null;
    return at ? `${status} · ${at}` : status;
  };
}

const pill = 'text-left whitespace-normal';

/** One book standing on its shelf, what you know about it written below. */
export function BookEntry({ item, list, onOpen }: Readonly<{ item: OwnLibraryItem; list: 'library' | 'wishlist'; onOpen: () => void }>) {
  const { t } = useTranslation(['library', 'domain']);
  const statusText = useStatusText();
  const { edition } = item;
  const status = statusText(item);
  // Just finished here: the stars below take the rating, so none are shown above.
  const [finished, setFinished] = useState(false);
  const authors = edition.authors.map((author) => author.name).join(', ');
  const details = [...item.tags.map((tag) => tag.name), t(`domain:format.${edition.format}`)].join(' · ');
  // A Wishlist entry marked "Got it" stays where it is, as one of your books.
  const got = list === 'wishlist' && item.ownership !== 'wishlist';

  return (
    <li className='group/entry relative flex min-w-0 flex-col'>
      <div className='flex justify-center px-2'>
        {/* The title below is the link to announce; the cover is the same one for a pointer. */}
        <Link to='/books/$editionId' params={{ editionId: edition.id }} onClick={onOpen} tabIndex={-1} aria-hidden>
          <Cover size='lg' title={edition.title} author={authors} src={edition.cover_url} seed={edition.id} className='max-[22rem]:w-32' />
        </Link>
      </div>
      {/* The ledge: each book draws its part, and the last one runs it to the end of the shelf. */}
      <div
        aria-hidden
        className='from-shelf to-shelf-edge relative -mr-px h-3 bg-linear-to-b after:absolute after:right-px after:left-0 after:top-full after:h-1.5 after:bg-linear-to-b after:from-black/15 after:to-transparent'
      >
        <div className='from-shelf to-shelf-edge absolute inset-y-0 left-full hidden w-screen bg-linear-to-b group-last/entry:block' />
      </div>
      <div className='flex flex-col items-start gap-1 px-2 pt-2.5'>
        <Link
          to='/books/$editionId'
          params={{ editionId: edition.id }}
          onClick={onOpen}
          className='focus-visible:ring-ring max-w-full rounded-sm font-serif text-lg leading-snug font-semibold wrap-anywhere hyphens-auto outline-none hover:underline focus-visible:ring-2'
        >
          {edition.title}
        </Link>
        {authors ? <p className='text-muted-foreground -mt-1 max-w-full text-sm wrap-anywhere'>{authors}</p> : null}
        {edition.series.map((series) => (
          <Link
            key={series.series_id}
            to='/series/$seriesId'
            params={{ seriesId: series.series_id }}
            className='text-primary focus-visible:ring-ring max-w-full rounded-sm text-sm wrap-anywhere outline-none hover:underline focus-visible:ring-2'
          >
            {[series.name, series.label ?? series.position].filter((part) => part != null && part !== '').join(' · ')}
          </Link>
        ))}
        {status || item.rating || item.lent || item.ownership === 'borrowed' || got ? (
          <div className='flex flex-wrap items-center gap-1.5'>
            {status ? (
              <Badge variant={item.reading_status === 'reading' ? 'primary' : 'neutral'} className={pill}>
                {status}
              </Badge>
            ) : null}
            {item.rating && !finished ? <Rating rating={item.rating} /> : null}
            {item.lent ? <Badge className={pill}>{t('entry.lent')}</Badge> : null}
            {item.ownership === 'borrowed' ? <Badge className={pill}>{t('entry.borrowed')}</Badge> : null}
            {got ? (
              <Badge variant='primary' className={pill}>
                {t('entry.inLibrary')}
              </Badge>
            ) : null}
          </div>
        ) : null}
        <p className='text-muted-foreground max-w-full text-xs wrap-anywhere'>{details}</p>
        <div className='mt-1'>
          {list === 'library' ? (
            <ReadingActions
              item={item}
              finished={finished}
              onFinished={() => {
                setFinished(true);
              }}
            />
          ) : null}
          {list === 'wishlist' && !got ? <WishActions item={item} /> : null}
        </div>
      </div>
    </li>
  );
}
