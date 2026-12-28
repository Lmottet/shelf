import { Link, Outlet } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useDocumentTitle } from '@/components/layout/use-document-title';

/** The Discord section of the Admin area: its title and sub-navigation around each of its pages. */
export function DiscordLayout() {
  const { t } = useTranslation('discord');
  useDocumentTitle(t('title'));
  return (
    <div className='flex flex-col gap-4'>
      <h1 className='text-2xl font-semibold'>{t('title')}</h1>
      <nav aria-label={t('nav')} className='flex flex-wrap gap-4 border-b pb-2'>
        <Link to='/admin/discord' activeOptions={{ exact: true }} className='text-muted-foreground [&.active]:text-foreground font-medium'>
          {t('guilds')}
        </Link>
        <Link to='/admin/discord/songs' className='text-muted-foreground [&.active]:text-foreground font-medium'>
          {t('songs.title')}
        </Link>
        <Link to='/admin/discord/triggers' className='text-muted-foreground [&.active]:text-foreground font-medium'>
          {t('triggers.title')}
        </Link>
        <Link to='/admin/discord/random-replies' className='text-muted-foreground [&.active]:text-foreground font-medium'>
          {t('randomReplies.title')}
        </Link>
        <Link to='/admin/discord/command-replies' className='text-muted-foreground [&.active]:text-foreground font-medium'>
          {t('commandReplies.title')}
        </Link>
        <Link to='/admin/discord/birthdays' className='text-muted-foreground [&.active]:text-foreground font-medium'>
          {t('birthdays.title')}
        </Link>
      </nav>
      <Outlet />
    </div>
  );
}
