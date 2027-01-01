import { Link, linkOptions, useRouterState } from '@tanstack/react-router';

import { BookOpen, ChartColumn, House, Library, LibraryBig, LogOut, MessageCircle, Newspaper, UserCog, Users } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { useBeside } from './beside/Beside';

/** A member's five places. */
export const memberPlaces = [
  // Exact: every address starts with `/`.
  { label: 'frame.places.home', icon: House, link: linkOptions({ to: '/', activeOptions: { exact: true, includeSearch: false } }) },
  { label: 'frame.places.library', icon: Library, link: linkOptions({ to: '/library' }) },
  { label: 'frame.places.circle', icon: Users, link: linkOptions({ to: '/circle' }) },
  { label: 'frame.places.clubs', icon: BookOpen, link: linkOptions({ to: '/meetings' }) },
  { label: 'frame.places.stats', icon: ChartColumn, link: linkOptions({ to: '/stats' }) },
] as const;

/** Admin mode's places, and the way out of it. */
export const adminPlaces = [
  { label: 'frame.admin.clubs', icon: BookOpen, link: linkOptions({ to: '/admin/clubs' }) },
  { label: 'frame.admin.blog', icon: Newspaper, link: linkOptions({ to: '/admin/blog' }) },
  // Not `/admin/catalogue/books`, so that it stays marked on the other tabs.
  { label: 'frame.admin.catalogue', icon: LibraryBig, link: linkOptions({ to: '/admin/catalogue' }) },
  { label: 'frame.admin.members', icon: UserCog, link: linkOptions({ to: '/admin/members' }) },
  { label: 'frame.admin.discord', icon: MessageCircle, link: linkOptions({ to: '/admin/discord' }) },
  { label: 'frame.admin.leave', icon: LogOut, link: linkOptions({ to: '/', activeOptions: { exact: true, includeSearch: false } }) },
] as const;

/**
 * The navigation, one `<nav>` for every width: a bar at the bottom of the screen on a phone, part
 * of the header from 1024 px. The link to where the User is, is marked (`aria-current`).
 */
export function PlacesNav({ places }: Readonly<{ places: readonly ((typeof memberPlaces)[number] | (typeof adminPlaces)[number])[] }>) {
  const { t } = useTranslation();
  // A page opened from a list stays part of the place the list is in.
  const { from } = useBeside();
  // Opened by itself, a book, a Series or an Author is part of the Library.
  const pathname = useRouterState({ select: ({ location }) => location.pathname });
  // A member's copy of a book is part of your Circle.
  const isTheirs = useRouterState({ select: ({ location }) => 'with' in location.search });
  const own = isTheirs ? '/circle' : '/library';
  const at = from ?? (/^\/(books|series|authors)\/[^/]+$/.test(pathname) ? own : pathname);
  // A member’s Library is part of your Circle, and a club’s page of the book clubs.
  let place = at;
  if (at.startsWith('/libraries/')) place = '/circle';
  else if (at.startsWith('/clubs/')) place = '/meetings';
  return (
    <nav aria-label={t('frame.navigation')} className='fixed inset-x-0 bottom-0 z-10 flex border-t bg-background lg:static lg:gap-1 lg:border-t-0'>
      {places.map(({ label, icon: Icon, link }) => (
        <Link
          key={link.to}
          {...link}
          {...(link.to !== '/' && place.startsWith(link.to) ? { 'aria-current': 'true' as const } : {})}
          className='flex min-w-0 flex-1 flex-col items-center gap-1 py-2 text-center text-xs leading-tight font-medium tracking-tight text-muted-foreground focus-ring focus-visible:ring-inset aria-[current]:bg-accent aria-[current]:text-foreground lg:flex-none lg:rounded-lg lg:px-3 lg:text-sm lg:tracking-normal lg:whitespace-nowrap'
        >
          <Icon aria-hidden className='size-5 lg:hidden' />
          {t(label)}
        </Link>
      ))}
    </nav>
  );
}
