import '@/features/series/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/layout/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/series/$seriesId')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('series');
  return <PageTitle>{t('title')}</PageTitle>;
}
