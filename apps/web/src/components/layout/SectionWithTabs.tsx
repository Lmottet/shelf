import { useState, type ReactNode } from 'react';

import { Link, Outlet, useRouter, useRouterState, type LinkOptions } from '@tanstack/react-router';

import { Badge } from '@/components/ui/badge';

import { PageTitle } from './PageTitle';
import { TitleNoteSlot } from './TitleNote';

interface Tab {
  label: string;
  link: LinkOptions;
  /** How many things wait there, if any: `said` is how it reads aloud. */
  waiting?: { count: number; said: string };
}

/**
 * A section's title and tabs around each of its pages, each tab with its own address. A page may
 * say something beside the title (a count) with `TitleNote`.
 */
export function SectionWithTabs({
  title,
  navLabel,
  tabs,
  children = <Outlet />,
}: Readonly<{ title: string; navLabel: string; tabs: readonly Tab[]; children?: ReactNode }>) {
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const router = useRouter();
  const pathname = useRouterState({ select: ({ location }) => location.pathname });
  // The first tab is the section itself.
  const tab = tabs.slice(1).find(({ link }) => router.buildLocation(link).pathname === pathname);
  return (
    <div className='flex flex-col gap-5'>
      <div>
        <div className='flex flex-wrap items-baseline gap-x-4 gap-y-1'>
          <PageTitle documentTitle={tab ? `${tab.label} · ${title}` : title}>{title}</PageTitle>
          <div ref={setSlot} className='tabular flex flex-1 items-baseline gap-3 text-sm text-muted-foreground' />
        </div>
        <nav aria-label={navLabel} className='mt-3 flex flex-wrap gap-x-3 border-b sm:gap-x-6'>
          {tabs.map(({ label, link, waiting }) => (
            <Link
              key={link.to}
              {...link}
              className='-mb-px border-b-2 border-transparent py-2 text-sm font-medium text-muted-foreground focus-ring hover:text-foreground pointer-coarse:py-3 [&.active]:border-primary [&.active]:text-foreground'
            >
              {label}
              {waiting ? (
                <>
                  <Badge variant='primary' aria-hidden className='tabular ml-1.5 px-1.5'>
                    {waiting.count}
                  </Badge>
                  <span className='sr-only'>, {waiting.said}</span>
                </>
              ) : null}
            </Link>
          ))}
        </nav>
      </div>
      <TitleNoteSlot value={slot}>{children}</TitleNoteSlot>
    </div>
  );
}
