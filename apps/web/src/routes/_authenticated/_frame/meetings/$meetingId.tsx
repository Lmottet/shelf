import '@/features/meetings/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/layout/PageTitle';

export const Route = createFileRoute('/_authenticated/_frame/meetings/$meetingId')({
  component: Page,
});

function Page() {
  const { t } = useTranslation('meetings');
  return <PageTitle>{t('meeting')}</PageTitle>;
}
