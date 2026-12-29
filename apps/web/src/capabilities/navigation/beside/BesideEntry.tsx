import type { ComponentProps, ReactNode } from 'react';

import { createLink } from '@tanstack/react-router';

import { cn } from '@/utils/cn';

interface EntryProps extends ComponentProps<'a'> {
  /** Decoration: the heading says the same. */
  cover?: ReactNode;
  heading: string;
  subtitle?: string;
  note?: string | null;
}

function Entry({ cover, heading, subtitle, note, className, ...props }: Readonly<EntryProps>) {
  return (
    <li>
      <a
        className={cn(
          'flex gap-3 rounded-lg p-2 outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset [&.active]:bg-primary-soft',
          className,
        )}
        {...props}
      >
        {cover ? <span aria-hidden>{cover}</span> : null}
        <span className='flex min-w-0 flex-col gap-0.5'>
          <span className='font-serif text-sm leading-snug font-semibold wrap-anywhere hyphens-auto'>{heading}</span>
          {subtitle ? <span className='text-xs wrap-break-word text-muted-foreground'>{subtitle}</span> : null}
          {note ? <span className='text-xs text-muted-foreground'>{note}</span> : null}
        </span>
      </a>
    </li>
  );
}

/**
 * One entry of the list kept beside a page, taking a `Link`'s address; the one open is marked. Give
 * it `replace`, so that "Full view" is one step back to the list.
 */
export const BesideEntry = createLink(Entry);
