import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { useBirthdays } from '@/domain/discord-content/queries';
import { useLanguage } from '@/libs/i18n';
import { formatDayAndMonth } from '@/utils/format';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/birthdays/');

/** Every Birthday, through the year. */
export function Birthdays() {
  const language = useLanguage();
  const { t } = useTranslation('discord');
  const { q = '' } = route.useSearch();
  const navigate = route.useNavigate();
  const birthdays = useBirthdays();
  const date = (month: number, day: number) => formatDayAndMonth(month, day, language);

  return (
    <ContentList
      title={t('birthdays.title')}
      empty={t('birthdays.empty')}
      create={
        <Button asChild>
          <Link to='/admin/discord/birthdays/new'>{t('birthdays.create')}</Link>
        </Button>
      }
      query={birthdays}
      texts={(birthday) => [birthday.name, birthday.body, date(birthday.month, birthday.day)]}
      filter={q}
      onFilter={(filter) => void navigate({ search: { q: filter || undefined }, replace: true })}
      row={(birthday) => (
        <div className='flex flex-col gap-1'>
          <Link to='/admin/discord/birthdays/$birthdayId' params={{ birthdayId: birthday.id }} className='font-medium wrap-break-word underline'>
            {birthday.name}
          </Link>
          <p className='text-sm'>{date(birthday.month, birthday.day)}</p>
          <p className='line-clamp-2 text-sm wrap-break-word whitespace-pre-line text-muted-foreground'>{birthday.body}</p>
          <ScopeSummary scope={{ all_guilds: false, guild_ids: birthday.guild_ids }} />
        </div>
      )}
    />
  );
}
