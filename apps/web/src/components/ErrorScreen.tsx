import { useQueryClient } from '@tanstack/react-query';
import { useRouter, type ErrorComponentProps } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

/** A screen that crashed, where it would have been: it says so and offers to try again. */
export function ErrorScreen({ reset }: Readonly<ErrorComponentProps>) {
  const { t } = useTranslation();
  const router = useRouter();
  const queryClient = useQueryClient();

  const retry = async () => {
    // What the screen crashed on may be an answer in the cache: ask again before drawing it.
    await queryClient.resetQueries();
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
