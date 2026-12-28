import '@/features/home/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/layout/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('home');
  return <PageTitle>{t('title')}</PageTitle>;
}
