import { useTranslation } from 'react-i18next';

import type { Invitation } from '@shelf/contract/model';
import { errorMessageKey, isNotFound } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useRevokeInvitation } from '@/domain/invitation/queries';
import { useUsers } from '@/domain/member/queries';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay } from '@/utils/format';

import { CopyOutcome, MessageText, useCopy, useInvitationMessage } from './Message';

interface RowProps {
  invitation: Invitation;
  onRevoke: () => void;
  onRevoked: () => void;
  /** It was not waiting any more. */
  onLapsed: () => void;
}

function Row({ invitation, onRevoke, onRevoked, onLapsed }: Readonly<RowProps>) {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const language = useLanguage();
  const revoke = useRevokeInvitation();
  const { email } = invitation;
  const message = useInvitationMessage(email);
  const { outcome, copy } = useCopy(message);

  // Not `mutate`’s callbacks: the row is gone by the time they would run.
  const send = async () => {
    onRevoke();
    try {
      await revoke.mutateAsync(invitation.id);
      onRevoked();
    } catch (error) {
      // Any other failure is shown under the row.
      if (isNotFound(error)) onLapsed();
    }
  };

  return (
    <li className='flex flex-col gap-2 py-3'>
      <div className='flex flex-wrap items-center gap-x-4 gap-y-2'>
        <div className='flex min-w-0 flex-1 basis-60 flex-col'>
          <p className='font-medium wrap-anywhere'>{email}</p>
          <p className='tabular text-sm text-muted-foreground'>{t('waiting.invited', { date: formatInstantDay(invitation.invited_at, language) })}</p>
        </div>
        <div className='flex flex-wrap gap-2'>
          <Button variant='outline' size='sm' className='max-sm:h-11' aria-label={t('message.copyNamed', { email })} onClick={() => void copy()}>
            {t('message.copy')}
          </Button>
          <Button
            variant='ghost'
            size='sm'
            className='max-sm:h-11'
            aria-label={t('waiting.revokeNamed', { email })}
            disabled={revoke.isPending}
            onClick={() => void send()}
          >
            {t('waiting.revoke')}
          </Button>
        </div>
      </div>
      <CopyOutcome outcome={outcome} />
      {outcome === 'failed' ? <MessageText>{message}</MessageText> : null}
      {revoke.error && !isNotFound(revoke.error) ? <ErrorAlert>{t(errorMessageKey(revoke.error))}</ErrorAlert> : null}
    </li>
  );
}

/** What says that an Invitation was no longer waiting when revoked: its row is gone by then. */
export function LapsedNotice({ email }: Readonly<{ email: string }>) {
  const { t } = useTranslation('adminMembers');
  const users = useUsers();
  const hasJoined = users.data?.some((user) => user.email.toLowerCase() === email);
  return <ErrorAlert>{t(hasJoined ? 'waiting.accepted' : 'waiting.lapsed', { email })}</ErrorAlert>;
}

/** The Invitations nobody has accepted yet, newest first. `onRevoked` moves the focus off a leaving row. */
export function Waiting({
  invitations,
  onRevoked,
  onLapsed,
}: Readonly<{ invitations: readonly Invitation[]; onRevoked: () => void; onLapsed: (email: string | null) => void }>) {
  return (
    <ul className='flex flex-col divide-y border-y'>
      {invitations.map((invitation) => (
        <Row
          key={invitation.id}
          invitation={invitation}
          onRevoke={() => {
            onLapsed(null);
          }}
          onRevoked={onRevoked}
          onLapsed={() => {
            onRevoked();
            onLapsed(invitation.email);
          }}
        />
      ))}
    </ul>
  );
}
