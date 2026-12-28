import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { useGuilds } from '@/domain/guild/queries';

import { GuildCard } from './GuildCard';

/** Every Guild the bot is in or has been in, one card each, in the API's order (left ones last). */
export function Guilds() {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();

  return (
    <Loaded query={guilds}>
      {(list) => (
        <section className='flex flex-col gap-3'>
          <h2 id='guilds-title' className='font-serif text-2xl font-semibold'>
            {t('guilds')}
          </h2>
          {list.length === 0 ? (
            <p className='text-muted-foreground'>{t('empty')}</p>
          ) : (
            <ul aria-labelledby='guilds-title' className='flex flex-col gap-3'>
              {list.map((guild) => (
                <li key={guild.id}>
                  <GuildCard guild={guild} />
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </Loaded>
  );
}
