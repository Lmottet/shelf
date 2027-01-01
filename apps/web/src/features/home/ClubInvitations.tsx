import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { ClubInvitation } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useAnswerInvitation, useClubInvitations } from '@/domain/club/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

function Invitation({ invitation }: Readonly<{ invitation: ClubInvitation }>) {
  const { t } = useTranslation(['home', 'errors']);
  const language = useLanguage();
  const titleId = useId();
  const answer = useAnswerInvitation(invitation.club_id);
  const club = invitation.club_name;
  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-2 rounded-2xl border border-primary/40 bg-card p-3.5 shadow-sm sm:p-5'>
      <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight wrap-anywhere'>
        {invitation.invited_by ? t('invitation.titleBy', { name: invitation.invited_by, club }) : t('invitation.title', { club })}
      </h2>
      <p className='text-sm wrap-anywhere text-muted-foreground'>{t('invitation.people', { names: formatList(invitation.people, language) })}</p>
      <p className='max-w-prose text-sm'>{t('invitation.opens')}</p>
      <div className='flex flex-wrap gap-3'>
        <Button
          disabled={answer.isPending}
          onClick={() => {
            answer.mutate(true);
          }}
        >
          {t('invitation.accept')}
        </Button>
        <Button
          variant='outline'

          disabled={answer.isPending}
          onClick={() => {
            answer.mutate(false);
          }}
        >
          {t('invitation.decline')}
        </Button>
      </div>
      {answer.error ? <ErrorAlert>{t(errorMessageKey(answer.error))}</ErrorAlert> : null}
    </section>
  );
}

/** The Book clubs asking you to join, said before anything else: accepting opens your Library. */
export function ClubInvitations() {
  const invitations = useClubInvitations().data ?? [];
  return invitations.map((invitation) => <Invitation key={invitation.club_id} invitation={invitation} />);
}
