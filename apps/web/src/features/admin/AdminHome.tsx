import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

/** The Admin area's home; a placeholder until the Admin screens (Invitations, Tags, Tag Suggestions, Users, Edition corrections) exist. */
export function AdminHome() {
  const { t } = useTranslation(['admin', 'discord']);
  return (
    <div className='flex flex-col gap-2'>
      <h1 className='text-2xl font-semibold'>{t('title')}</h1>
      <p className='text-muted-foreground'>{t('placeholder')}</p>
      <Link to='/admin/discord' className='w-fit font-medium underline underline-offset-4'>
        {t('discord:title')}
      </Link>
    </div>
  );
}
