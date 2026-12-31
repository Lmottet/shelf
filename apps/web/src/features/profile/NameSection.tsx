import { useRouteContext } from '@tanstack/react-router';

import { useForm, useFormState } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { displayNameRefusal, displayNameRefusalMessageKey, errorMessageKey, validateDisplayName } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { useRefusal } from '@/components/form/use-refusal';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { checkDisplayName } from '@/domain/me/display-name';
import { useRenameMe } from '@/domain/me/queries';

const namespaces = ['profile', 'errors'] as const;

interface Values {
  displayName: string;
}

/** The display name, saved with a button, beside the Google account it belongs to. */
export function NameSection() {
  const { t } = useTranslation(namespaces);
  const { me } = useRouteContext({ from: '/_authenticated' });
  const form = useForm<Values>({ defaultValues: { displayName: me.display_name ?? '' } });
  const rename = useRenameMe();
  const { isDirty } = useFormState({ control: form.control });

  const submit = form.handleSubmit(({ displayName }) => {
    const check = validateDisplayName(displayName);
    if (!check.ok) return;
    rename.mutate(check.value, {
      onSuccess: (saved) => {
        // What was typed during the save stays, still to be saved.
        form.reset({ displayName: saved.display_name ?? check.value }, { keepValues: form.getValues('displayName') !== displayName });
      },
    });
  });

  // A refusal with a reason shows on the field; anything else, by the button.
  const failure = useRefusal(form, rename.error, (error) => {
    const refusal = displayNameRefusal(error);
    return 'reason' in refusal ? { field: 'displayName', message: displayNameRefusalMessageKey(refusal) } : undefined;
  });

  return (
    <FieldMessagesContext value={namespaces}>
      <Form {...form}>
        <form noValidate className='flex flex-col gap-3' onSubmit={(event) => void submit(event)}>
          <div className='flex items-start gap-2'>
            <Field control={form.control} name='displayName' label={t('name')} rules={{ validate: checkDisplayName }} className='min-w-0 flex-1'>
              {(field) => <Input autoComplete='nickname' isTouchSized {...field} />}
            </Field>
            {/* Level with the input, under the height of its label. */}
            <Button
              type='submit'
              variant={isDirty ? 'default' : 'outline'}
              className='mt-[1.375rem]'
              isTouchSized
              disabled={!isDirty || rename.isPending}
            >
              {t('save')}
            </Button>
          </div>
          {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
          <p role='status' className='text-sm font-medium empty:hidden'>
            {!isDirty && rename.isSuccess ? t('saved') : null}
          </p>
          <p className='text-sm wrap-anywhere text-muted-foreground'>{me.email}</p>
        </form>
      </Form>
      <UnsavedChangesGuard unsaved={() => isDirty} />
    </FieldMessagesContext>
  );
}
