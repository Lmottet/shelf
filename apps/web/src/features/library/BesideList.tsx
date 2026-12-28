import { useEffect, useRef } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Cover } from '@/components/ui/cover';
import { cn } from '@/lib/cn';

import type { Beside } from './Beside';
import { useStatusText } from './BookEntry';
import { useOwnItems } from './items';

/** The list a book was opened from, kept beside it in a narrow column. */
export function BesideList({ beside, editionId }: Readonly<{ beside: Beside; editionId: string }>) {
  const { t } = useTranslation('library');
  const statusText = useStatusText();
  const items = useOwnItems();
  const byId = new Map(items.data?.map((item) => [item.id, item]));
  const shown = beside.ids.flatMap((id) => byId.get(id) ?? []);
  const currentRef = useRef<HTMLAnchorElement>(null);
  const isRead = items.data !== undefined;

  useEffect(() => {
    currentRef.current?.scrollIntoView({ block: 'nearest' });
  }, [editionId, isRead]);

  return (
    <nav aria-label={t('beside.list')} className='sticky top-4 max-h-[calc(100svh-7rem)] self-start overflow-y-auto pr-2 max-lg:hidden'>
      <ul className='flex flex-col gap-1'>
        {shown.map((item) => {
          const { edition } = item;
          const isOpen = edition.id === editionId;
          return (
            <li key={item.id}>
              <Link
                to='/books/$editionId'
                params={{ editionId: edition.id }}
                // Replaced, so that "Full view" is one step back to the list.
                replace
                aria-current={isOpen ? 'page' : undefined}
                ref={isOpen ? currentRef : undefined}
                className={cn(
                  'hover:bg-accent focus-visible:ring-ring flex gap-3 rounded-lg p-2 outline-none focus-visible:ring-2 focus-visible:ring-inset',
                  isOpen && 'bg-primary-soft hover:bg-primary-soft',
                )}
              >
                <span aria-hidden>
                  <Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />
                </span>
                <span className='flex min-w-0 flex-col gap-0.5'>
                  <span className='font-serif text-sm leading-snug font-semibold wrap-anywhere hyphens-auto'>{edition.title}</span>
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
