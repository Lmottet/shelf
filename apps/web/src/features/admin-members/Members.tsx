import { useTranslation } from 'react-i18next';

import type { UserSummary } from '@shelf/contract/model';
import { errorMessageKey, isNotFound } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useSetOrganiserPermission } from '@/domain/club/queries';
import { useRemoveMember } from '@/domain/member/queries';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay } from '@/utils/format';

import { ChangeEmail } from './ChangeEmail';
import { DisableMember } from './DisableMember';
import { CopyOutcome, MessageText, useCopy, useNewSignInMessage } from './Message';

/** Until they sign in with the new address: what to pass on to them. */
function NewSignIn({ email }: Readonly<{ email: string }>) {
  const { t } = useTranslation('adminMembers');
  const message = useNewSignInMessage(email);
  const { outcome, copy } = useCopy(message);
  return (
    <>
      <Button variant='outline' size='sm' className='self-start' aria-label={t('message.copyNamed', { email })} onClick={() => void copy()}>
        {t('message.copy')}
      </Button>
      <CopyOutcome outcome={outcome} />
      {outcome === 'failed' ? <MessageText>{message}</MessageText> : null}
    </>
  );
}

/** The email for someone who hasn't chosen a name. */
const nameOf = (user: UserSummary) => user.display_name ?? user.email;

/** Whether they may create Book clubs. */
function OrganiserPermission({ user, name }: Readonly<{ user: UserSummary; name: string }>) {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const set = useSetOrganiserPermission();
  return (
    <>
      <Button
        variant='ghost'
        size='sm'

        disabled={set.isPending}
        aria-label={t(user.organiser ? 'organiser.revokeNamed' : 'organiser.grantNamed', { name })}
        onClick={() => {
          set.mutate({ userId: user.id, organiser: !user.organiser });
        }}
      >
        {t(user.organiser ? 'organiser.revoke' : 'organiser.grant')}
      </Button>
      {set.error ? <ErrorAlert>{t(errorMessageKey(set.error))}</ErrorAlert> : null}
    </>
  );
}

/** `onRemoved` moves the focus off a row about to leave the list. */
function Row({ user, onRemoved }: Readonly<{ user: UserSummary; onRemoved: () => void }>) {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const language = useLanguage();
  const remove = useRemoveMember();
  const name = nameOf(user);

  // Not `mutate`’s callbacks: the row is gone by the time they would run.
  const send = async () => {
    try {
      await remove.mutateAsync(user.id);
      onRemoved();
    } catch (error) {
      // Gone already: the row left with the list read again. Any other failure is shown under it.
      if (isNotFound(error)) onRemoved();
    }
  };

  const block = (label: 'remove.deletedLabel' | 'remove.keptLabel', text: 'remove.deleted' | 'remove.kept') => (
    <span className='block text-left'>
      <strong className='font-semibold text-foreground'>{t(label)}</strong> {t(text)}
    </span>
  );

  return (
    <li className='flex flex-col gap-2 py-3'>
      <div className='flex flex-wrap items-center gap-x-4 gap-y-1'>
        <div className='flex min-w-0 flex-1 basis-60 flex-col'>
          <p className='flex flex-wrap items-center gap-x-2 gap-y-1'>
            <span className='font-medium wrap-anywhere'>{name}</span>
            {user.role === 'admin' ? <Badge variant='outline'>{t('admin')}</Badge> : null}
            {user.organiser && user.role !== 'admin' ? <Badge variant='outline'>{t('organiser.badge')}</Badge> : null}
            {user.disabled ? <Badge variant='destructive'>{t('disabled')}</Badge> : null}
            {user.awaiting_sign_in ? <Badge variant='outline'>{t('awaited')}</Badge> : null}
          </p>
          {user.display_name ? <p className='text-sm wrap-anywhere text-muted-foreground'>{user.email}</p> : null}
        </div>
        <p className='tabular text-sm text-muted-foreground'>{t('joined', { date: formatInstantDay(user.created_at, language) })}</p>
      </div>
      {/* Nothing here applies to an Admin. */}
      {user.role === 'admin' ? null : (
        <div className='flex flex-wrap gap-2'>
          <OrganiserPermission user={user} name={name} />
          <ChangeEmail user={user} name={name} />
          <DisableMember user={user} name={name} />
          <ConfirmDialog
            trigger={
              <Button variant='ghost' size='sm' className='text-destructive' aria-label={t('remove.named', { name })}>
                {t('remove.action')}
              </Button>
            }
            title={t('remove.title', { name })}
            description={
              <span className='flex flex-col gap-3'>
                {block('remove.deletedLabel', 'remove.deleted')}
                {block('remove.keptLabel', 'remove.kept')}
                <span className='block text-left'>{t('remove.after')}</span>
              </span>
            }
            cancel={t('remove.keep')}
            confirm={t('remove.confirm')}
            onConfirm={() => {
              if (!remove.isPending) void send();
            }}
          />
        </div>
      )}
      {user.awaiting_sign_in && !user.disabled ? <NewSignIn email={user.email} /> : null}
      {remove.error && !isNotFound(remove.error) ? <ErrorAlert>{t(errorMessageKey(remove.error))}</ErrorAlert> : null}
    </li>
  );
}

/** Every member, by name. */
export function Members({ users, onRemoved }: Readonly<{ users: readonly UserSummary[]; onRemoved: () => void }>) {
  const { t } = useTranslation('adminMembers');
  const language = useLanguage();
  return (
    <ul aria-label={t('title')} className='flex flex-col divide-y border-y'>
      {users
        .toSorted((a, b) => nameOf(a).localeCompare(nameOf(b), language))
        .map((user) => (
          <Row key={user.id} user={user} onRemoved={onRemoved} />
        ))}
    </ul>
  );
}
