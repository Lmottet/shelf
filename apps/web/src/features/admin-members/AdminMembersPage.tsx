import { useId, useState } from 'react';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent } from '@/components/ui/dialog';
import { useInvitations } from '@/domain/invitation/queries';
import { useUsers } from '@/domain/member/queries';
import { useDialogSubject } from '@/hooks/use-dialog-subject';
import { useOpener } from '@/hooks/use-opener';

import { InviteForm } from './InviteForm';
import { Members } from './Members';
import { LapsedNotice, Waiting } from './Waiting';

/** Who is in the group, who is invited, and the ways to invite and remove. */
export function AdminMembersPage() {
  const { t } = useTranslation('adminMembers');
  const id = useId();
  const users = useUsers();
  const invitations = useInvitations();
  // Here, not beside its button: the first Invitation takes away the one that opened it.
  const inviting = useDialogSubject<null>();
  const [lapsed, setLapsed] = useState<string | null>(null);
  const { fallbackRef, remember, returnFocus, leaveRow } = useOpener<HTMLDivElement>();
  const pending = invitations.data?.filter((one) => one.status === 'pending');

  const invite = (
    <Button
      className='self-start'
      isTouchSized
      onClick={(event) => {
        remember(event.currentTarget);
        setLapsed(null);
        inviting.open(null);
      }}
    >
      <Plus aria-hidden />
      {t('invite.action')}
    </Button>
  );

  return (
    <div ref={fallbackRef} tabIndex={-1} className='flex w-full max-w-3xl min-w-0 flex-col gap-10 focus:outline-none'>
      <div className='flex flex-col gap-5'>
        <div className='flex flex-wrap items-center justify-between gap-3'>
          <PageTitle>{t('title')}</PageTitle>
          {/* With nobody waiting, that part offers it instead. */}
          {pending?.length || invitations.isLoadingError ? invite : null}
        </div>
        <Loaded query={users}>{(all) => <Members users={all} onRemoved={leaveRow} />}</Loaded>
      </div>
      <section aria-labelledby={id} className='flex flex-col gap-3'>
        <h2 id={id} className='font-serif text-2xl font-semibold tracking-tight'>
          {t('waiting.title')}
        </h2>
        {lapsed === null ? null : <LapsedNotice email={lapsed} />}
        <Loaded query={invitations}>
          {() =>
            pending?.length ? (
              <Waiting invitations={pending} onRevoked={leaveRow} onLapsed={setLapsed} />
            ) : (
              <EmptyState message={t('waiting.none')}>{invite}</EmptyState>
            )
          }
        </Loaded>
      </section>
      <Dialog
        open={inviting.isOpen}
        onOpenChange={(isOpen) => {
          if (!isOpen) inviting.close();
        }}
      >
        <DialogContent
          className='max-h-[calc(100dvh-2rem)] overflow-y-auto'
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            returnFocus();
          }}
        >
          <InviteForm key={inviting.opening} />
        </DialogContent>
      </Dialog>
    </div>
  );
}
