import { linkOptions } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { SectionWithTabs } from '@/components/layout/SectionWithTabs';

const tabs = [
  { label: 'tabs.books', link: linkOptions({ to: '/admin/catalogue/books' }) },
  { label: 'tabs.authors', link: linkOptions({ to: '/admin/catalogue/authors' }) },
  { label: 'tabs.series', link: linkOptions({ to: '/admin/catalogue/series' }) },
  { label: 'tabs.tags', link: linkOptions({ to: '/admin/catalogue/tags' }) },
  { label: 'tabs.suggestions', link: linkOptions({ to: '/admin/catalogue/suggestions' }) },
] as const;

/** The Catalogue of Admin mode: its title and tabs around each of its lists. */
export function CatalogueLayout() {
  const { t } = useTranslation('admin');
  return <SectionWithTabs title={t('catalogue')} navLabel={t('catalogueNav')} tabs={tabs.map(({ label, link }) => ({ label: t(label), link }))} />;
}
