import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { listBirthdays } from '@shelf/contract';
import { birthdayList } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';
import { dayAndMonth } from './date';

const route = getRouteApi('/_authenticated/_frame/admin/discord/birthdays/');

export function useBirthdays() {
  return useQuery(birthdayList.options((signal) => unwrap(listBirthdays({ signal }))));
}

/** Every Birthday, through the year. */
export function Birthdays() {
  const { t, i18n } = useTranslation('discord');
  const { q = '' } = route.useSearch();
  const navigate = route.useNavigate();
  const birthdays = useBirthdays();
  const date = (month: number, day: number) => dayAndMonth(month, day, i18n.resolvedLanguage);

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
          <p className='text-muted-foreground line-clamp-2 text-sm wrap-break-word whitespace-pre-line'>{birthday.body}</p>
          <ScopeSummary scope={{ all_guilds: false, guild_ids: birthday.guild_ids }} />
        </div>
      )}
    />
  );
}
