import { Link, Outlet, type LinkOptions } from '@tanstack/react-router';

import { PageTitle } from './PageTitle';

/** A section's title and tabs around each of its pages, each tab with its own address. */
export function SectionWithTabs({
  title,
  navLabel,
  tabs,
}: Readonly<{ title: string; navLabel: string; tabs: readonly { label: string; link: LinkOptions }[] }>) {
  return (
    <div className='flex flex-col gap-4'>
      <PageTitle>{title}</PageTitle>
      <nav aria-label={navLabel} className='flex flex-wrap gap-4 border-b pb-2'>
        {tabs.map(({ label, link }) => (
          <Link key={link.to} {...link} className='text-muted-foreground [&.active]:text-foreground font-medium'>
            {label}
          </Link>
        ))}
      </nav>
      <Outlet />
    </div>
  );
}
