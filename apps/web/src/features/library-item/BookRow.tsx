import { useId, type ReactNode } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { useAddItem, useOwnItems } from '@/domain/library-item/queries';

import { useHeard } from './heard';
import { RowActions } from './RowActions';
import { useYours } from './yours';
import { YoursBadge } from './YoursBadge';

/** The id of a row's title link, where focus goes back to. */
export const rowLinkId = (editionId: string) => `book-${editionId}`;

/**
 * Your mark on a book, or "Wishlist" for one that is not in your Library. Neither until your Library
 * is read.
 */
function YourPlace({ edition, describedBy, markId }: Readonly<{ edition: Edition; describedBy: string | undefined; markId: string }>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const items = useOwnItems();
  const mark = useYours()(edition.id);
  const add = useAddItem();
  const isHeard = useHeard();
  if (!items.data) return null;
  const item = items.data.find((held) => held.edition.id === edition.id);
  if (mark && item) {
    return (
      <>
        <YoursBadge id={markId} mark={mark} />
        {item.reading_status === 'not_started' && isHeard(edition) ? <Badge>{t('entry.heard')}</Badge> : null}
        <RowActions key={item.id} item={item} linkId={rowLinkId(edition.id)} />
      </>
    );
  }
  return (
    <>
      <Button
        variant='outline'
        size='sm'
        disabled={add.isPending}
        aria-label={t('add.wishlistBook', { title: edition.title })}
        aria-describedby={describedBy}
        onClick={() => {
          add.mutate(
            { edition_id: edition.id, ownership: 'wishlist' },
            {
              // The button is gone: the book's title takes its focus.
              onSuccess: () => {
                document.querySelector<HTMLElement>(`#${CSS.escape(rowLinkId(edition.id))}`)?.focus({ preventScroll: true });
              },
            },
          );
        }}
      >
        {t('add.wishlist')}
      </Button>
      {add.error ? <ErrorAlert>{t(errorMessageKey(add.error))}</ErrorAlert> : null}
    </>
  );
}

/** One book of a list that is not a Library: what it is, and where you stand with it. */
export function BookRow({
  edition,
  facts,
  onOpen,
  children,
  headingAs: Heading = 'h2',
}: Readonly<{
  edition: Edition;
  /** What tells this book from another, such as its year and language. */
  facts: readonly (string | number | null | undefined)[];
  onOpen: (linkId: string) => void;
  /** Between the title and the facts, such as its Authors. */
  children?: ReactNode;
  /** One level down where the list stands under a heading of its own. */
  headingAs?: 'h2' | 'h3';
}>) {
  const factsId = useId();
  // Said with the title, which takes the focus once the Wishlist button is gone.
  const markId = useId();
  const said = facts.filter((fact) => fact != null && fact !== '').join(' · ');
  const id = rowLinkId(edition.id);
  const open = () => {
    onOpen(id);
  };

  return (
    <li className='flex min-w-0 gap-3 py-4 sm:gap-4'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link to='/books/$editionId' params={{ editionId: edition.id }} onClick={open} tabIndex={-1} aria-hidden className='self-start'>
        <Cover size='card' title={edition.title} src={edition.cover_url} seed={edition.id} />
      </Link>
      <div className='flex min-w-0 flex-1 flex-col items-start gap-2 sm:flex-row sm:justify-between sm:gap-4'>
        <div className='flex max-w-full min-w-0 flex-col items-start gap-1'>
          <Heading className='max-w-full font-serif text-base leading-snug font-semibold wrap-anywhere sm:text-lg'>
            <Link
              id={id}
              to='/books/$editionId'
              params={{ editionId: edition.id }}
              onClick={open}
              aria-describedby={markId}
              className='block rounded-sm touch-link focus-ring hover:underline'
            >
              {edition.title}
            </Link>
          </Heading>
          {children}
          {said ? (
            <p id={factsId} className='tabular max-w-full text-sm wrap-anywhere text-muted-foreground'>
              {said}
            </p>
          ) : null}
        </div>
        <div className='flex max-w-full shrink-0 flex-wrap items-center gap-2 sm:max-w-48 sm:flex-col sm:items-end sm:gap-1'>
          <YourPlace edition={edition} describedBy={said ? factsId : undefined} markId={markId} />
        </div>
      </div>
    </li>
  );
}
