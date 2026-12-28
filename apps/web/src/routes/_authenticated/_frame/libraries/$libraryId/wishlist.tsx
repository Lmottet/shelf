import '@/features/member-library/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/layout/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/libraries/$libraryId/wishlist')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('memberLibrary');
  return <PageTitle>{t('wishlist')}</PageTitle>;
}
