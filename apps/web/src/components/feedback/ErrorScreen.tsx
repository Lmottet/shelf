import { useQueryClient } from '@tanstack/react-query';
import { useRouter, type ErrorComponentProps } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { meKeys } from '@shelf/shared';

import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';

/** A screen that crashed, where it would have been: it says so and offers to try again. */
export function ErrorScreen({ reset }: Readonly<ErrorComponentProps>) {
  const { t } = useTranslation();
  useDocumentTitle(t('crash.title'));
  const router = useRouter();
  const queryClient = useQueryClient();

  const retry = async () => {
    // What the screen crashed on may be an answer in the cache: ask again before drawing it. Not
    // who is signed in: the guard would send them to /login if asking again failed.
    await queryClient.resetQueries({ predicate: ({ queryKey }) => queryKey[0] !== meKeys.all[0] });
    await router.invalidate();
    reset();
  };

  return (
    <div role='alert' className='flex flex-col items-center gap-4 text-center'>
      <h1 className='text-2xl font-semibold'>{t('crash.title')}</h1>
      <p className='text-muted-foreground'>{t('crash.description')}</p>
      <Button onClick={() => void retry()}>{t('crash.retry')}</Button>
    </div>
  );
}
