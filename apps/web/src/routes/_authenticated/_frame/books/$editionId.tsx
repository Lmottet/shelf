import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/books/$editionId')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('book');
  return <PageTitle>{t('title')}</PageTitle>;
}
