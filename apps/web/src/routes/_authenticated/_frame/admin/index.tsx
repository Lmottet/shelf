import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

export const Route = createFileRoute('/_authenticated/_frame/admin/')({
  component: AdminHome,
});

// A placeholder until the Admin screens (Invitations, Tags, Tag Suggestions, Users, Edition corrections) exist.
function AdminHome() {
  const { t } = useTranslation();
  return (
    <div className='flex flex-col gap-2'>
      <h1 className='text-2xl font-semibold'>{t('admin.title')}</h1>
      <p className='text-muted-foreground'>{t('admin.placeholder')}</p>
    </div>
  );
}
