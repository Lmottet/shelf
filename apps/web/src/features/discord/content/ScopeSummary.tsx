import { useTranslation } from 'react-i18next';

import { Badge } from '@/components/ui/badge';
import { useGuilds } from '@/domain/guild/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

import { isShownNowhere, type Scope } from './scope';

/** Where an entry shows, on its line of a list. */
export function ScopeSummary({ scope }: Readonly<{ scope: Scope }>) {
  const language = useLanguage();
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  if (isShownNowhere(scope)) return <Badge variant='destructive'>{t('content.nowhere')}</Badge>;
  if (scope.all_guilds) return <span className='text-sm text-muted-foreground'>{t('content.allGuilds')}</span>;
  if (!guilds.data) return null;
  const names = guilds.data
    .filter((guild) => scope.guild_ids.includes(guild.id))
    .map((guild) => (guild.left_at ? t('content.leftGuild', { name: guild.name }) : guild.name));
  return <span className='text-sm wrap-break-word text-muted-foreground'>{formatList(names, language)}</span>;
}
