import { linkOptions } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { SectionWithTabs } from '@/components/layout/SectionWithTabs';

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
  return <SectionWithTabs title={t('title')} navLabel={t('nav')} tabs={tabs.map(({ label, link }) => ({ label: t(label), link }))} />;
}
