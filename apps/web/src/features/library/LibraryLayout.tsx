import { Link, linkOptions, Outlet } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

const tabs = [
  // Exact: every other tab's address starts with this one.
  { label: 'tabs.books', link: linkOptions({ to: '/library', activeOptions: { exact: true, includeSearch: false } }) },
  { label: 'tabs.wishlist', link: linkOptions({ to: '/library/wishlist' }) },
  { label: 'tabs.loans', link: linkOptions({ to: '/library/loans' }) },
  { label: 'tabs.quotes', link: linkOptions({ to: '/library/quotes' }) },
] as const;

/** My library: its title and tabs around each of them. */
export function LibraryLayout() {
  const { t } = useTranslation('library');
  return (
    <div className='flex flex-col gap-4'>
      <h1 className='text-2xl font-semibold'>{t('title')}</h1>
      <nav aria-label={t('nav')} className='flex flex-wrap gap-4 border-b pb-2'>
        {tabs.map(({ label, link }) => (
          <Link key={link.to} {...link} className='text-muted-foreground [&.active]:text-foreground font-medium'>
            {t(label)}
          </Link>
        ))}
      </nav>
      <Outlet />
    </div>
  );
}
