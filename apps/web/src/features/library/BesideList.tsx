import { useEffect, useRef } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Cover } from '@/components/ui/cover';
import { cn } from '@/lib/cn';

import type { Beside } from './beside';
import { useStatusText } from './BookEntry';
import { useOwnItems } from './items';

/** The list a book was opened from, kept beside it in a narrow column. */
export function BesideList({ beside, editionId }: Readonly<{ beside: Beside; editionId: string }>) {
  const { t } = useTranslation('library');
  const statusText = useStatusText();
  const items = useOwnItems();
  const byId = new Map(items.data?.map((item) => [item.id, item]));
  const current = useRef<HTMLAnchorElement>(null);
  const read = items.data !== undefined;

  useEffect(() => {
    current.current?.scrollIntoView?.({ block: 'nearest' });
  }, [editionId, read]);

  return (
    <nav aria-label={t('beside.list')} className='sticky top-4 max-h-[calc(100svh-7rem)] self-start overflow-y-auto pr-2 max-lg:hidden'>
      <ul className='flex flex-col gap-1'>
        {beside.ids.flatMap((id) => {
          const item = byId.get(id);
          if (!item) return [];
          const { edition } = item;
          const open = edition.id === editionId;
          return (
            <li key={id}>
              <Link
                to='/books/$editionId'
                params={{ editionId: edition.id }}
                // Replaced, so that "Full view" is one step back to the list.
                replace
                aria-current={open ? 'page' : undefined}
                ref={open ? current : undefined}
                className={cn(
                  'hover:bg-accent focus-visible:ring-ring flex gap-3 rounded-lg p-2 outline-none focus-visible:ring-2 focus-visible:ring-inset',
                  open && 'bg-primary-soft hover:bg-primary-soft',
                )}
              >
                <span aria-hidden>
                  <Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />
                </span>
                <span className='flex min-w-0 flex-col gap-0.5'>
                  <span className='font-serif leading-snug font-semibold wrap-break-word'>{edition.title}</span>
                  <span className='text-muted-foreground text-xs wrap-break-word'>{edition.authors.map((author) => author.name).join(', ')}</span>
                  <span className='text-muted-foreground text-xs'>{statusText(item)}</span>
                </span>
              </Link>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
