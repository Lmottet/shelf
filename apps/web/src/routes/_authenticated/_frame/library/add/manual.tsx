import '@/features/library/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/layout/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/library/add/manual')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('library');
  return <PageTitle>{t('addManual')}</PageTitle>;
}
