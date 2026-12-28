import { useMutation, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, useNavigate } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { updateMe } from '@shelf/contract';
import { displayNameRefusal, displayNameRefusalMessageKey, meKeys, validateDisplayName } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { CenteredPage } from '@/components/layout/CenteredPage';
import { Button } from '@/components/ui/button';
import { Form, FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { unwrap } from '@/libs/api';
import { shownLanguage } from '@/libs/i18n';
import { takeReturnPath } from '@/utils/return-path';

const route = getRouteApi('/_authenticated/display-name');

interface Values {
  displayName: string;
}

/** A field error holds the message's key, translated when shown. */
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
  const { t, i18n } = useTranslation(['displayName', 'errors']);
  const { me } = route.useRouteContext();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const form = useForm<Values>({ defaultValues: { displayName: me.google_name ?? '' } });

  const save = useMutation({
    mutationFn: async (displayName: string) => {
      const language = shownLanguage(i18n);
      const saved = await unwrap(updateMe({ display_name: displayName, language }));
      // Switched while the name was being saved.
      const now = shownLanguage(i18n);
      return now === language ? saved : unwrap(updateMe({ language: now }));
    },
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
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
          <FormField
            control={form.control}
            name='displayName'
            rules={{ validate: checkDisplayName }}
            render={({ field, fieldState }) => (
              <FormItem>
                <FormLabel>{t('label')}</FormLabel>
                <FormControl>
                  <Input autoComplete='nickname' autoFocus {...field} />
                </FormControl>
                <FormMessage>{fieldState.error?.message ? t(fieldState.error.message as MessageKey) : null}</FormMessage>
              </FormItem>
            )}
          />
          {failure === undefined ? null : <ErrorAlert>{t(displayNameRefusalMessageKey(failure))}</ErrorAlert>}
          <Button type='submit' size='lg' disabled={save.isPending}>
            {t('submit')}
          </Button>
        </form>
      </Form>
    </CenteredPage>
  );
}
