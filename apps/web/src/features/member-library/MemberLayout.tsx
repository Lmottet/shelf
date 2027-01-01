import { Navigate, Outlet, useRouterState } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { SectionWithTabs } from '@/components/layout/SectionWithTabs';
import { useMemberBadges, useMemberLibrary, useMemberStats } from '@/domain/library-item/member';

import { tabLinks } from './links';
import { sorted } from './shelved';

/** Whether there is anything to show under "stats". While that is not known, the tab stays. */
function useHasStats(libraryId: string) {
  const stats = useMemberStats(libraryId, null);
  const badges = useMemberBadges(libraryId);
  return !(stats.data?.books_finished === 0 && badges.data?.badges.length === 0);
}

/** Your own id goes to My library, at the same tab. */
function ToOwn() {
  const pathname = useRouterState({ select: ({ location }) => location.pathname });
  if (pathname.endsWith('/stats')) return <Navigate to='/stats' replace />;
  return <Navigate to={pathname.endsWith('/wishlist') ? '/library/wishlist' : '/library'} replace />;
}

/** A member's name, and a tab for each thing they have. */
export function MemberLayout({ libraryId }: Readonly<{ libraryId: string }>) {
  const { t } = useTranslation('memberLibrary');
  const library = useMemberLibrary(libraryId);
  const hasStats = useHasStats(libraryId);
  const isAtWishlist = useRouterState({ select: ({ location }) => location.pathname.endsWith('/wishlist') });

  return (
    <Loaded query={library} isOneThing>
      {({ library: header, items }) => {
        if (header.is_own) return <ToOwn />;
        const name = header.owner.display_name ?? t('aMember');
        if (items.length === 0) {
          return (
            <div className='flex flex-col gap-4'>
              <BackLink to='circle' />
              <PageTitle>{name}</PageTitle>
              <p>{t('noBook')}</p>
            </div>
          );
        }
        const { owned, wished, reading } = sorted(items);
        const links = tabLinks(libraryId);
        const hasBooks = owned.length > 0 || reading.length > 0;
        const tabs = [
          hasBooks ? { label: t('books'), link: links.books } : null,
          // With nothing but a Wishlist, the Library's own address shows it.
          wished.length > 0 ? { label: t('wishlist'), link: hasBooks || isAtWishlist ? links.wishlist : links.books } : null,
          hasStats ? { label: t('stats'), link: links.stats } : null,
        ].filter((tab) => tab !== null);
        return (
          <div className='flex flex-col gap-4'>
            <BackLink to='circle' />
            <SectionWithTabs title={name} navLabel={t('nav')} tabs={tabs}>
              <Outlet />
            </SectionWithTabs>
          </div>
        );
      }}
    </Loaded>
  );
}
