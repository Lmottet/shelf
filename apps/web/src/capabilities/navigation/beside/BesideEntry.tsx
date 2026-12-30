import type { ComponentProps, ReactNode } from 'react';

import { createLink } from '@tanstack/react-router';

import { cn } from '@/utils/cn';

import { useBeside } from './Beside';

interface EntryProps extends ComponentProps<'a'> {
  /** Decoration: the heading says the same. */
  cover?: ReactNode;
  heading: string;
  subtitle?: string;
  note?: string | null;
  /** Tells two entries of one address apart, in a list that can hold a book twice. */
  entryKey?: string;
  /** For a heading that is not a book's title, such as a date: the serif is for books. */
  plain?: boolean;
}

function Entry({ cover, heading, subtitle, note, className, entryKey, plain, href, onClick, ...props }: Readonly<EntryProps>) {
  const { picked, pick } = useBeside();
  // Another entry of the same address was chosen: this one is not the one open.
  const isOther = entryKey !== undefined && picked !== null && picked.key !== entryKey && picked.pathname === href;
  return (
    <li>
      <a
        className={cn('flex gap-3 rounded-lg p-2 focus-ring hover:bg-accent focus-visible:ring-inset [&.active]:bg-primary-soft', className)}
        {...props}
        href={href}
        {...(isOther
          ? {
              'aria-current': undefined,
              'data-status': undefined,
              className: cn('flex gap-3 rounded-lg p-2 focus-ring hover:bg-accent focus-visible:ring-inset', className?.replace('active', '')),
            }
          : {})}
        onClick={(event) => {
          if (entryKey !== undefined && href !== undefined) pick({ key: entryKey, pathname: href });
          onClick?.(event);
        }}
      >
        {cover ? <span aria-hidden>{cover}</span> : null}
        <span className='flex min-w-0 flex-col gap-0.5'>
          <span className={cn('text-sm leading-snug font-semibold wrap-anywhere', !plain && 'font-serif')}>{heading}</span>
          {subtitle ? <span className='text-xs wrap-break-word text-muted-foreground'>{subtitle}</span> : null}
          {note ? <span className='text-xs text-muted-foreground'>{note}</span> : null}
        </span>
      </a>
    </li>
  );
}

/**
 * One entry of the list kept beside a page, taking a `Link`'s address; the one open is marked. Give
 * it `replace`, so that "Back to the list" is one step back to the list.
 */
export const BesideEntry = createLink(Entry);
