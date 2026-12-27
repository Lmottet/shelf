import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';

/** A list that could not be read, offering to try again. */
export function LoadFailure({ error, onRetry }: Readonly<{ error: Error; onRetry: () => void }>) {
  const { t } = useTranslation(['discord', 'errors']);
  return (
    <div className='flex flex-col items-start gap-3'>
      <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert>
      <Button type='button' variant='outline' onClick={onRetry}>
        {t('content.retry')}
      </Button>
    </div>
  );
}
