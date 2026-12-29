import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, ReadingPosition } from '@shelf/contract/model';

import { Badge } from '@/components/ui/badge';
import { Cover } from '@/components/ui/cover';

import { positionOf } from './wording';

interface BeingReadProps {
  edition: Edition;
  progress?: ReadingPosition | null;
  /** Whose it is: the book opens with their copy. */
  libraryId: string;
  /** Your mark on it. */
  yours: string | null;
  /** The id of the title's link, to give focus back to. */
  linkId: string;
  onOpen: () => void;
}

/** A book someone else is reading: its percentage, or else where they are as they logged it. */
export function BeingRead({ edition, progress, libraryId, yours, linkId, onOpen }: Readonly<BeingReadProps>) {
  const { t } = useTranslation('libraryItem');
  const percent = progress?.percent;
  const authors = edition.authors.map((author) => author.name).join(', ');
  const search = { with: libraryId };

  return (
    <li className='flex min-w-0 gap-3'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link
        to='/books/$editionId'
        params={{ editionId: edition.id }}
        search={search}
        onClick={onOpen}
        tabIndex={-1}
        aria-hidden
        className='self-start'
      >
        <Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />
      </Link>
      <div className='flex min-w-0 flex-1 flex-col items-start gap-1'>
        <p className='max-w-full font-serif text-base leading-snug font-semibold wrap-anywhere sm:text-lg'>
          <Link
            id={linkId}
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            search={search}
            onClick={onOpen}
            className='block rounded-sm focus-ring hover:underline max-sm:py-1'
          >
            {edition.title}
          </Link>
        </p>
        {authors ? <p className='max-w-full text-sm wrap-anywhere text-muted-foreground'>{authors}</p> : null}
        {percent == null ? (
          progress && <p className='tabular text-sm wrap-anywhere'>{positionOf(edition, progress, t)}</p>
        ) : (
          <div className='flex w-full max-w-xs items-center gap-2'>
            <span aria-hidden className='h-1.5 flex-1 overflow-hidden rounded-full bg-primary-soft'>
              <span className='block h-full rounded-full bg-primary' style={{ width: `${percent}%` }} />
            </span>
            <span className='tabular text-sm'>{t('entry.percent', { percent })}</span>
          </div>
        )}
        {yours ? <Badge className='text-left whitespace-normal'>{yours}</Badge> : null}
      </div>
    </li>
  );
}
