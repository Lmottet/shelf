import { useMutation, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, useNavigate } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { updateMe } from '@shelf/contract';
import { displayNameMessageKey, errorMessageKey, isDisplayNameTaken, meKeys, validateDisplayName } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { Form, FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { unwrap } from '@/lib/api';
import { takeReturnPath } from '@/lib/return-path';

const route = getRouteApi('/_authenticated/display-name');

interface Values {
  displayName: string;
}

/** A field error holds the message's key, translated when shown. */
type MessageKey = ReturnType<typeof displayNameMessageKey>;

/** The shared rule, as a form rule: true, or the key of what is wrong. */
function checkDisplayName(value: string): true | MessageKey {
  const check = validateDisplayName(value);
  return check.ok || displayNameMessageKey(check.reason);
}

/** The step a User goes through once, before anything else: choosing the name other Users see. */
export function DisplayNameStep() {
  const { t } = useTranslation(['common', 'errors']);
  const { me } = route.useRouteContext();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const form = useForm<Values>({ defaultValues: { displayName: me.google_name ?? '' } });

  const save = useMutation({
    mutationFn: (displayName: string) => unwrap(updateMe({ display_name: displayName })),
    onSuccess: async () => {
      // The guard reads the User again on the way out, and now lets them through.
      await queryClient.invalidateQueries({ queryKey: meKeys.all });
      await navigate({ href: takeReturnPath() ?? '/', replace: true });
    },
    onError: (error) => {
      if (isDisplayNameTaken(error)) form.setError('displayName', { message: displayNameMessageKey('taken') }, { shouldFocus: true });
    },
  });

  const submit = form.handleSubmit(({ displayName }) => {
    const check = validateDisplayName(displayName);
    // The API stores the trimmed name.
    if (check.ok) save.mutate(check.value);
  });

  const failure = save.error === null || isDisplayNameTaken(save.error) ? undefined : save.error;

  return (
    <main className='mx-auto flex min-h-svh w-full max-w-sm flex-col justify-center gap-6 p-6'>
      <div className='flex flex-col gap-2'>
        <h1 className='text-2xl font-semibold'>{t('displayName.title')}</h1>
        <p className='text-muted-foreground'>{t('displayName.intro')}</p>
      </div>
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
          <FormField
            control={form.control}
            name='displayName'
            rules={{ validate: checkDisplayName }}
            render={({ field, fieldState }) => (
              <FormItem>
                <FormLabel>{t('displayName.label')}</FormLabel>
                <FormControl>
                  <Input autoComplete='nickname' autoFocus {...field} />
                </FormControl>
                <FormMessage>{fieldState.error?.message ? t(fieldState.error.message as MessageKey) : null}</FormMessage>
              </FormItem>
            )}
          />
          {failure === undefined ? null : (
            <p role='alert' className='border-destructive/50 text-destructive rounded-md border p-3 text-sm'>
              {t(errorMessageKey(failure))}
            </p>
          )}
          <Button type='submit' size='lg' disabled={save.isPending}>
            {t('displayName.submit')}
          </Button>
        </form>
      </Form>
    </main>
  );
}
