import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Badge } from '@/components/ui/badge';
import { useAllClubs } from '@/domain/club/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

/** Every Book club, to find one left without an Organiser and to open one to manage it. */
export function AdminClubsPage() {
  const { t } = useTranslation('adminClubs');
  const language = useLanguage();
  const clubs = useAllClubs();
  return (
    <div className='flex w-full flex-col gap-6'>
      <PageTitle>{t('title')}</PageTitle>
      <Loaded query={clubs}>
        {(found) =>
          found.length === 0 ? (
            <p className='text-muted-foreground'>{t('empty')}</p>
          ) : (
            <ul aria-label={t('title')} className='divide-y border-y'>
              {found.map((club) => (
                <li key={club.id} className='grid gap-x-6 gap-y-1 py-3 md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_8rem]'>
                  <Link
                    to='/clubs/$clubId'
                    params={{ clubId: club.id }}
                    className='rounded-sm touch-link font-semibold wrap-anywhere text-primary focus-ring hover:underline'
                  >
                    {club.name}
                  </Link>
                  {club.organisers.length > 0 ? (
                    <p className='text-sm wrap-anywhere'>{t('organisedBy', { names: formatList(club.organisers, language) })}</p>
                  ) : (
                    <p>
                      <Badge variant='destructive'>{t('noOrganiser')}</Badge>
                    </p>
                  )}
                  <p className='tabular text-sm text-muted-foreground md:text-right'>{t('people', { count: club.people })}</p>
                </li>
              ))}
            </ul>
          )
        }
      </Loaded>
    </div>
  );
}
