import { useId } from 'react';

import { useQuery } from '@tanstack/react-query';
import { Link, useNavigate } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useClubs, useCreateClub } from '@/domain/club/queries';
import { meQuery } from '@/libs/session/session';

import { ClubNameDialog } from './ClubNameDialog';

function NewClub() {
  const { t } = useTranslation('meetings');
  const navigate = useNavigate();
  const create = useCreateClub();
  return (
    <ClubNameDialog
      trigger={
        <Button variant='outline' className='self-start'>
          <Plus aria-hidden />
          {t('club.new')}
        </Button>
      }
      title={t('club.new')}
      submit={t('club.create')}
      isBusy={create.isPending}
      error={create.error}
      onSave={async (name) => {
        const club = await create.mutateAsync(name);
        await navigate({ to: '/clubs/$clubId', params: { clubId: club.id } });
      }}
    />
  );
}

/** The clubs you are in, and, for an Organiser, the way to start one. */
export function MyClubs() {
  const { t } = useTranslation('meetings');
  const titleId = useId();
  const clubs = useClubs();
  const me = useQuery(meQuery);
  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-3'>
      <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('club.yours')}
      </h2>
      <Loaded query={clubs}>
        {(found) =>
          found.length === 0 ? (
            <p className='text-muted-foreground'>{t(me.data?.organiser ? 'club.noneOrganiser' : 'club.none')}</p>
          ) : (
            <ul className='flex flex-col divide-y border-y'>
              {found.map((club) => (
                <li key={club.id} className='flex flex-col items-start gap-1 py-3'>
                  <Link
                    to='/clubs/$clubId'
                    params={{ clubId: club.id }}
                    className='rounded-sm touch-link font-semibold wrap-anywhere text-primary focus-ring hover:underline'
                  >
                    {club.name}
                  </Link>
                  <p className='tabular flex flex-wrap items-center gap-2 text-sm text-muted-foreground'>
                    {t('club.peopleCount', { count: club.people })}
                    {club.organiser ? <Badge variant='outline'>{t('club.organiser')}</Badge> : null}
                  </p>
                </li>
              ))}
            </ul>
          )
        }
      </Loaded>
      {me.data?.organiser ? <NewClub /> : null}
    </section>
  );
}
