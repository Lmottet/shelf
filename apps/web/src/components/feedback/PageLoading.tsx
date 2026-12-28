import { LoaderCircle } from 'lucide-react';
import { useTranslation } from 'react-i18next';

/** Shown while a route loads; a first call can wait about a minute for the API to wake. */
export function PageLoading() {
  const { t } = useTranslation();
  return (
    <div role='status' className='text-muted-foreground flex min-h-svh items-center justify-center gap-2'>
      <LoaderCircle aria-hidden className='size-5 animate-spin motion-reduce:animate-none' />
      {t('loading')}
    </div>
  );
}
