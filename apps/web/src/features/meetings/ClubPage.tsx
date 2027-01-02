import { useId, useState } from 'react';

import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { BookClub, ClubPerson } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import {
  useCancelInvitation,
  useClub,
  useDeleteClub,
  useInvitableUsers,
  useInvite,
  useRemoveFromClub,
  useRenameClub,
  useSetClubOrganiser,
} from '@/domain/club/queries';
import { byWhen } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';
import { meQuery } from '@/libs/session/session';

import { ClubNameDialog } from './ClubNameDialog';
import { MeetingCard } from './MeetingCard';

const route = getRouteApi('/_authenticated/_frame/clubs/$clubId');

const sectionHeading = 'font-serif text-2xl font-semibold tracking-tight';

function useViewerId() {
  return useQuery(meQuery).data?.id;
}

function Person({ club, person }: Readonly<{ club: BookClub; person: ClubPerson }>) {
  const { t } = useTranslation(['meetings', 'meetingView', 'errors']);
  const viewerId = useViewerId();
  const remove = useRemoveFromClub(club.id);
  const organising = useSetClubOrganiser(club.id);
  const name = person.user.display_name ?? t('meetingView:unnamed');
  const isYou = person.user.id === viewerId;
  // Its last Organiser is told why they can neither leave nor stop, in place of the buttons.
  const isStuck = isYou && person.last_organiser;
  const { remove: canRemove, appoint: canAppoint } = person.you_may;
  const canDemote = person.you_may.demote && !isStuck;
  const failure = latestPress(remove, organising).error;
  return (
    <li className='flex flex-col gap-2 py-3'>
      <div className='flex flex-wrap items-center gap-x-4 gap-y-2'>
        <p className='flex min-w-0 flex-1 basis-40 flex-wrap items-center gap-2'>
          <span className='font-medium wrap-anywhere'>{name}</span>
          {isYou ? <span className='text-sm text-muted-foreground'>{t('club.you')}</span> : null}
          {person.organiser ? <Badge variant='outline'>{t('club.organiser')}</Badge> : null}
        </p>
        <div className='flex flex-wrap gap-2 empty:hidden'>
          {canAppoint || canDemote ? (
            <Button
              variant='ghost'
              size='sm'

              disabled={organising.isPending}
              aria-label={t(canDemote ? 'club.demoteNamed' : 'club.appointNamed', { name })}
              onClick={() => {
                organising.mutate({ userId: person.user.id, organiser: !canDemote });
              }}
            >
              {t(canDemote ? 'club.demote' : 'club.appoint')}
            </Button>
          ) : null}
          {canRemove ? (
            <ConfirmDialog
              trigger={
                <Button variant='ghost' size='sm' className='text-destructive' aria-label={t('club.removeNamed', { name })}>
                  {t('remove')}
                </Button>
              }
              title={t('club.removeTitle', { name, club: club.name })}
              description={t('club.removeWarning')}
              cancel={t('cancel')}
              confirm={t('remove')}
              onConfirm={() => {
                remove.mutate(person.user.id);
              }}
            />
          ) : null}
        </div>
      </div>
      {isStuck ? <p className='text-sm text-muted-foreground'>{t('club.lastOrganiser')}</p> : null}
      {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
    </li>
  );
}

function Invite({ club }: Readonly<{ club: BookClub }>) {
  const { t } = useTranslation(['meetings', 'errors']);
  const id = useId();
  const invitable = useInvitableUsers(club.id, club.organiser);
  const invite = useInvite(club.id);
  const [chosen, setChosen] = useState('');
  const users = invitable.data ?? [];
  const picked = users.some((user) => user.id === chosen) ? chosen : '';
  return (
    <form
      className='flex flex-col gap-2'
      onSubmit={(event) => {
        event.preventDefault();
        if (picked) invite.mutate(picked);
      }}
    >
      <Label htmlFor={id}>{t('club.invite')}</Label>
      <div className='flex flex-wrap gap-2'>
        <NativeSelect
          id={id}
          value={picked}

          onChange={(event) => {
            setChosen(event.target.value);
          }}
        >
          <option value=''>{t('club.pick')}</option>
          {users.map((user) => (
            <option key={user.id} value={user.id}>
              {user.display_name}
            </option>
          ))}
        </NativeSelect>
        <Button type='submit' disabled={!picked || invite.isPending}>
          {t('club.send')}
        </Button>
      </div>
      <p className='text-sm text-muted-foreground'>{t(invitable.data && users.length === 0 ? 'club.nobodyToInvite' : 'club.inviteHint')}</p>
      {invite.error ? <ErrorAlert>{t(errorMessageKey(invite.error))}</ErrorAlert> : null}
    </form>
  );
}

function Pending({ club }: Readonly<{ club: BookClub }>) {
  const { t } = useTranslation(['meetings', 'meetingView', 'errors']);
  const cancel = useCancelInvitation(club.id);
  if (club.invitations.length === 0) return null;
  return (
    <div className='flex flex-col gap-2'>
      <h3 className='font-semibold'>{t('club.waiting')}</h3>
      <ul aria-label={t('club.waiting')} className='flex flex-col divide-y border-y'>
        {club.invitations.map(({ user }) => {
          const name = user.display_name ?? t('meetingView:unnamed');
          return (
            <li key={user.id} className='flex items-center justify-between gap-3 py-2'>
              <span className='wrap-anywhere'>{name}</span>
              <Button
                variant='ghost'
                size='sm'

                disabled={cancel.isPending}
                aria-label={t('club.cancelNamed', { name })}
                onClick={() => {
                  cancel.mutate(user.id);
                }}
              >
                {t('club.cancelInvitation')}
              </Button>
            </li>
          );
        })}
      </ul>
      {cancel.error ? <ErrorAlert>{t(errorMessageKey(cancel.error))}</ErrorAlert> : null}
    </div>
  );
}

function ClubMeetings({ club }: Readonly<{ club: BookClub }>) {
  const { t } = useTranslation('meetings');
  const meetings = useMeetings();
  const [openedAt] = useState(() => Date.now());
  return (
    <section className='flex flex-col gap-4'>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <h2 className={sectionHeading}>{t('club.meetings')}</h2>
        {club.organiser ? (
          <Button asChild>
            <Link to='/meetings/new' search={{ club: club.id }}>
              <Plus aria-hidden />
              {t('club.newMeeting')}
            </Link>
          </Button>
        ) : null}
      </div>
      <Loaded query={meetings}>
        {(found) => {
          const { upcoming, past } = byWhen(
            found.filter((meeting) => meeting.club.id === club.id),
            openedAt,
          );
          if (upcoming.length + past.length === 0) return <p className='text-muted-foreground'>{t('club.noMeeting')}</p>;
          return (
            <ul className='flex flex-col gap-3'>
              {[...upcoming, ...past].map((meeting) => (
                <MeetingCard key={meeting.id} meeting={meeting} now={openedAt} isInClubPage />
              ))}
            </ul>
          );
        }}
      </Loaded>
    </section>
  );
}

function Leave({ club }: Readonly<{ club: BookClub }>) {
  const { t } = useTranslation(['meetings', 'errors']);
  const navigate = useNavigate();
  const viewerId = useViewerId();
  const isLastOrganiser = club.people.some((person) => person.user.id === viewerId && person.last_organiser);
  const toClubs = () => navigate({ to: '/meetings', replace: true });
  const leave = useRemoveFromClub(club.id, toClubs);
  const remove = useDeleteClub(club.id, toClubs);
  const failure = latestPress(leave, remove).error;
  return (
    <div className='flex flex-col items-start gap-3 border-t pt-5'>
      {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
      <div className='flex flex-wrap gap-3'>
        {viewerId && !isLastOrganiser && club.joined ? (
          <ConfirmDialog
            trigger={<Button variant='outline'>{t('club.leave')}</Button>}
            title={t('club.leaveTitle', { club: club.name })}
            description={t('club.leaveWarning')}
            cancel={t('cancel')}
            confirm={t('club.leave')}
            onConfirm={() => {
              leave.mutate(viewerId);
            }}
          />
        ) : null}
        {club.can_manage ? (
          <ConfirmDialog
            trigger={
              <Button variant='outline' className='text-destructive'>
                {t('club.delete')}
              </Button>
            }
            title={t('club.deleteTitle', { club: club.name })}
            description={t('club.deleteWarning')}
            cancel={t('cancel')}
            confirm={t('delete')}
            onConfirm={() => {
              remove.mutate();
            }}
          />
        ) : null}
      </div>
    </div>
  );
}

function Club({ club }: Readonly<{ club: BookClub }>) {
  const { t } = useTranslation('meetings');
  const rename = useRenameClub(club.id);
  return (
    <>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <PageTitle>{club.name}</PageTitle>
        {club.can_manage ? (
          <ClubNameDialog
            trigger={<Button variant='outline'>{t('club.rename')}</Button>}
            title={t('club.rename')}
            submit={t('save')}
            name={club.name}
            isBusy={rename.isPending}
            error={rename.error}
            onSave={(name) => rename.mutateAsync(name)}
          />
        ) : null}
      </div>
      <div className='grid items-start gap-10 lg:grid-cols-[minmax(0,1fr)_22rem]'>
        {club.joined ? <ClubMeetings club={club} /> : <p className='text-muted-foreground'>{t('club.notJoined')}</p>}
        <section className='flex flex-col gap-4'>
          <h2 className={sectionHeading}>{t('club.people')}</h2>
          <ul aria-label={t('club.people')} className='flex flex-col divide-y border-y'>
            {club.people.map((person) => (
              <Person key={person.user.id} club={club} person={person} />
            ))}
          </ul>
          <Pending club={club} />
          {club.organiser ? <Invite club={club} /> : null}
        </section>
      </div>
      <Leave club={club} />
    </>
  );
}

/** One Book club: its Meetings, who is in it, and what its Organisers do. */
export function ClubPage() {
  const { clubId } = route.useParams();
  const club = useClub(clubId);
  return (
    <div key={clubId} className='flex w-full min-w-0 flex-col gap-8'>
      <BackLink to='meetings' />
      <Loaded query={club} isOneThing>
        {(found) => <Club club={found} />}
      </Loaded>
    </div>
  );
}
