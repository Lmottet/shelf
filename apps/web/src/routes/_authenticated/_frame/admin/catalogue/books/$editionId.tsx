import '@/features/admin/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { PageTitle } from '@/components/layout/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/books/$editionId')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('admin');
  return (
    <WithBeside>
      <PageTitle>{t('book')}</PageTitle>
    </WithBeside>
  );
}
