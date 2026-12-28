import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { Button } from '@/components/ui/button';

import { ErrorAlert } from './ErrorAlert';

/** Something that could not be read, offering to try again. */
export function LoadFailure({ error, message, onRetry }: Readonly<{ error: Error; message?: string; onRetry: () => void }>) {
  const { t } = useTranslation(['app', 'errors']);
  return (
    <div className='flex flex-col items-start gap-3'>
      <ErrorAlert>{message ?? t(errorMessageKey(error))}</ErrorAlert>
      <Button type='button' variant='outline' onClick={onRetry}>
        {t('retry')}
      </Button>
    </div>
  );
}
