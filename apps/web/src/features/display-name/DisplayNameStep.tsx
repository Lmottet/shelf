import { useMutation, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, useNavigate } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { displayNameRefusal, displayNameRefusalMessageKey, meKeys, validateDisplayName } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { CenteredPage } from '@/components/layout/CenteredPage';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { saveDisplayName } from '@/domain/me/queries';
import { shownLanguage } from '@/libs/i18n';
import { takeReturnPath } from '@/utils/return-path';

const route = getRouteApi('/_authenticated/display-name');

const namespaces = ['displayName', 'errors'] as const;

interface Values {
  displayName: string;
}

type MessageKey = ReturnType<typeof displayNameRefusalMessageKey>;

/** The shared rule, as a form rule: true, or the key of what is wrong. */
function checkDisplayName(value: string): true | MessageKey {
  const check = validateDisplayName(value);
  return check.ok || displayNameRefusalMessageKey({ reason: check.reason });
}

/**
 * The step a User goes through once, before anything else: choosing the name other Users see. The
 * language on screen is saved with it, since Me's is only a default until then.
 */
export function DisplayNameStep() {
  const { t, i18n } = useTranslation(namespaces);
  useDocumentTitle(t('title'));
  const { me } = route.useRouteContext();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const form = useForm<Values>({ defaultValues: { displayName: me.google_name ?? '' } });

  const save = useMutation({
    mutationFn: (displayName: string) => saveDisplayName(displayName, () => shownLanguage(i18n)),
    onSuccess: async (saved) => {
      // The guard reads the User again on the way out, and now lets them through.
      queryClient.setQueryData(meKeys.detail(), saved);
      await navigate({ href: takeReturnPath() ?? '/', replace: true });
    },
    onError: (error) => {
      const refusal = displayNameRefusal(error);
      if ('reason' in refusal) form.setError('displayName', { message: displayNameRefusalMessageKey(refusal) }, { shouldFocus: true });
    },
  });

  const submit = form.handleSubmit(({ displayName }) => {
    const check = validateDisplayName(displayName);
    // The API stores the trimmed name.
    if (check.ok) save.mutate(check.value);
  });

  // A refusal with a reason shows on the field; anything else, above the button.
  const refusal = save.error === null ? undefined : displayNameRefusal(save.error);
  const failure = refusal === undefined || 'reason' in refusal ? undefined : refusal;

  return (
    <CenteredPage>
      <div className='flex flex-col gap-2'>
        <h1 className='text-2xl font-semibold'>{t('title')}</h1>
        <p className='text-muted-foreground'>{t('intro')}</p>
      </div>
      <FieldMessagesContext value={namespaces}>
        <Form {...form}>
          <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
            <Field control={form.control} name='displayName' label={t('label')} rules={{ validate: checkDisplayName }}>
              {(field) => <Input autoComplete='nickname' autoFocus {...field} />}
            </Field>
            {failure === undefined ? null : <ErrorAlert>{t(displayNameRefusalMessageKey(failure))}</ErrorAlert>}
            <Button type='submit' size='lg' disabled={save.isPending}>
              {t('submit')}
            </Button>
          </form>
        </Form>
      </FieldMessagesContext>
    </CenteredPage>
  );
}
