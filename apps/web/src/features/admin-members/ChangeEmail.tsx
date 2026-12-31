import { useEffect, useState } from 'react';

import { useForm, useFormState } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { UserSummary } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { useChangeMemberEmail } from '@/domain/member/queries';

/** The content of the dialog. Mounted only while it is open, so that each opening starts afresh. */
function ChangeEmailForm({ user, name, onChanged }: Readonly<{ user: UserSummary; name: string; onChanged: () => void }>) {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const form = useForm<{ email: string }>({ defaultValues: { email: '' } });
  const change = useChangeMemberEmail();
  const { setError } = form;
  const { isDirty } = useFormState({ control: form.control });
  const isNotEmail = change.error instanceof ApiError && change.error.code === 'validation';

  useEffect(() => {
    if (isNotEmail) setError('email', { message: 'invite.notEmail' }, { shouldFocus: true });
  }, [change.error, isNotEmail, setError]);

  const send = form.handleSubmit(async ({ email }) => {
    if (change.isPending) return;
    try {
      await change.mutateAsync({ id: user.id, email: email.trim() });
      onChanged();
    } catch {
      // Shown in the form.
    }
  });

  return (
    <>
      <DialogHeader>
        <DialogTitle className='wrap-break-word'>{t('email.named', { name })}</DialogTitle>
        <DialogDescription>{t('email.description')}</DialogDescription>
      </DialogHeader>
      <FieldMessagesContext value='adminMembers'>
        <UnsavedChangesGuard unsaved={() => isDirty && !change.isSuccess} />
        <Form {...form}>
          <form noValidate className='flex flex-col gap-5' onSubmit={(event) => void send(event)}>
            <Field
              control={form.control}
              name='email'
              label={t('email.label')}
              rules={{ validate: (typed) => typed.trim() !== '' || 'invite.required' }}
            >
              {(input) => <Input type='email' autoComplete='off' isTouchSized {...input} />}
            </Field>
            {!isNotEmail && change.error ? <ErrorAlert>{t(errorMessageKey(change.error))}</ErrorAlert> : null}
            <DialogFooter>
              <DialogClose asChild>
                <Button type='button' variant='outline' isTouchSized>
                  {t('cancel')}
                </Button>
              </DialogClose>
              <Button type='submit' isTouchSized disabled={change.isPending}>
                {t('email.submit')}
              </Button>
            </DialogFooter>
          </form>
        </Form>
      </FieldMessagesContext>
    </>
  );
}

export function ChangeEmail({ user, name }: Readonly<{ user: UserSummary; name: string }>) {
  const { t } = useTranslation('adminMembers');
  const [isOpen, setIsOpen] = useState(false);
  return (
    <Dialog open={isOpen} onOpenChange={setIsOpen}>
      <DialogTrigger asChild>
        <Button variant='outline' size='sm' isTouchSized aria-label={t('email.named', { name })}>
          {t('email.action')}
        </Button>
      </DialogTrigger>
      <DialogContent className='max-h-[calc(100dvh-2rem)] overflow-y-auto'>
        <ChangeEmailForm
          user={user}
          name={name}
          onChanged={() => {
            setIsOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
