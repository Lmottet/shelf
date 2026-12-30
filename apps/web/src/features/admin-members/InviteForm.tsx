import { useEffect } from 'react';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { ApiError, errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { DialogClose, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { useInvitations, useInvite } from '@/domain/invitation/queries';
import { useUsers } from '@/domain/member/queries';

import { CopyOutcome, MessageText, useCopy, useInvitationMessage } from './Message';

/** What the dialog turns into: the message to pass on. */
function Invited({ email }: Readonly<{ email: string }>) {
  const { t } = useTranslation('adminMembers');
  const message = useInvitationMessage(email);
  const { outcome, copy } = useCopy(message);
  return (
    <>
      <DialogHeader>
        <DialogTitle>{t('invite.doneTitle')}</DialogTitle>
        <DialogDescription>{t('invite.doneDescription')}</DialogDescription>
      </DialogHeader>
      <MessageText>{message}</MessageText>
      <CopyOutcome outcome={outcome} />
      <DialogFooter>
        <DialogClose asChild>
          <Button variant='outline' className='max-sm:h-11'>
            {t('invite.close')}
          </Button>
        </DialogClose>
        {/* The field it replaces had the focus. */}
        <Button autoFocus className='max-sm:h-11' onClick={() => void copy()}>
          {t('message.copy')}
        </Button>
      </DialogFooter>
    </>
  );
}

/** The content of the invite dialog. Mounted only while it is open, so that each opening starts afresh. */
export function InviteForm() {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const form = useForm<{ email: string }>({ defaultValues: { email: '' } });
  const invite = useInvite();
  const users = useUsers();
  const invitations = useInvitations();
  const { setError } = form;
  const { isDirty } = form.formState;

  // The API has one `conflict` for both: the lists, read again since, say which.
  const refused = (error: unknown) => {
    if (!(error instanceof ApiError)) return null;
    if (error.code === 'validation') return 'invite.notEmail';
    if (error.code !== 'conflict') return null;
    const asked = invite.variables?.toLowerCase();
    if (users.data?.some((user) => user.email.toLowerCase() === asked)) return 'invite.member';
    const isPending = invitations.data?.some((one) => one.status === 'pending' && one.email === asked);
    return isPending ? 'invite.pending' : 'invite.taken';
  };
  const refusal = refused(invite.error);

  useEffect(() => {
    if (refusal) setError('email', { message: refusal }, { shouldFocus: true });
  }, [invite.error, refusal, setError]);

  if (invite.data) return <Invited email={invite.data.email} />;

  const send = form.handleSubmit(({ email }) => {
    if (!invite.isPending) invite.mutate(email.trim());
  });

  return (
    <>
      <DialogHeader>
        <DialogTitle>{t('invite.title')}</DialogTitle>
        <DialogDescription>{t('invite.description')}</DialogDescription>
      </DialogHeader>
      <FieldMessagesContext value='adminMembers'>
        <UnsavedChangesGuard unsaved={() => isDirty && !invite.isSuccess} />
        <Form {...form}>
          <form noValidate className='flex flex-col gap-5' onSubmit={(event) => void send(event)}>
            <Field
              control={form.control}
              name='email'
              label={t('invite.email')}
              rules={{ validate: (typed) => typed.trim() !== '' || 'invite.required' }}
            >
              {(input) => <Input type='email' autoComplete='off' className='max-sm:h-11' {...input} />}
            </Field>
            {!refusal && invite.error ? <ErrorAlert>{t(errorMessageKey(invite.error))}</ErrorAlert> : null}
            <DialogFooter>
              <DialogClose asChild>
                <Button type='button' variant='outline' className='max-sm:h-11'>
                  {t('invite.cancel')}
                </Button>
              </DialogClose>
              <Button type='submit' className='max-sm:h-11' disabled={invite.isPending}>
                {t('invite.submit')}
              </Button>
            </DialogFooter>
          </form>
        </Form>
      </FieldMessagesContext>
    </>
  );
}
