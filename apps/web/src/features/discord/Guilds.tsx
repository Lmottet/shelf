import { useQuery } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { listGuilds } from '@shelf/contract';
import { guildsQueryOptions } from '@shelf/shared';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { unwrap } from '@/libs/api';

import { GuildCard } from './GuildCard';

/** Every Guild the bot is in or has been in, one card each, in the API's order (left ones last). */
export function Guilds() {
  const { t } = useTranslation('discord');
  const guilds = useQuery(guildsQueryOptions((signal) => unwrap(listGuilds({ signal }))));

  if (guilds.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (guilds.isLoadingError) return <LoadFailure error={guilds.error} onRetry={() => void guilds.refetch()} />;

  return (
    <section className='flex flex-col gap-3'>
      <h2 id='guilds-title' className='font-serif text-2xl font-semibold'>
        {t('guilds')}
      </h2>
      {guilds.data.length === 0 ? (
        <p className='text-muted-foreground'>{t('empty')}</p>
      ) : (
        <ul aria-labelledby='guilds-title' className='flex flex-col gap-3'>
          {guilds.data.map((guild) => (
            <li key={guild.id}>
              <GuildCard guild={guild} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
