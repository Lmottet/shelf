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
        <Link to='/admin/discord' activeOptions={{ exact: true }} className='font-medium text-muted-foreground [&.active]:text-foreground'>
          {t('guilds')}
        </Link>
        <Link to='/admin/discord/songs' className='font-medium text-muted-foreground [&.active]:text-foreground'>
          {t('songs.title')}
        </Link>
        <Link to='/admin/discord/triggers' className='font-medium text-muted-foreground [&.active]:text-foreground'>
          {t('triggers.title')}
        </Link>
        <Link to='/admin/discord/random-replies' className='font-medium text-muted-foreground [&.active]:text-foreground'>
          {t('randomReplies.title')}
        </Link>
        <Link to='/admin/discord/command-replies' className='font-medium text-muted-foreground [&.active]:text-foreground'>
          {t('commandReplies.title')}
        </Link>
        <Link to='/admin/discord/birthdays' className='font-medium text-muted-foreground [&.active]:text-foreground'>
          {t('birthdays.title')}
        </Link>
      </nav>
      <Outlet />
    </div>
  );
}
