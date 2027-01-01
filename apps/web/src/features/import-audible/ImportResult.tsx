import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import type { ImportOutcome } from '@/domain/library-item/audible-import';

/** What the import did, with what it could not do. */
export function ImportResult({ outcome, onRetry }: Readonly<{ outcome: ImportOutcome; onRetry: () => void }>) {
  const { t } = useTranslation(['importAudible', 'errors']);
  return (
    <div className='flex flex-col items-start gap-4'>
      <p role='status'>{t('added', { count: outcome.added })}</p>
      {outcome.read > 0 ? <p>{t('read', { count: outcome.read })}</p> : null}
      {outcome.onLoan.length > 0 ? (
        <div className='text-sm'>
          <p>{t('onLoan')}</p>
          <ul className='list-disc pl-5'>
            {outcome.onLoan.map((title) => (
              <li key={title}>{title}</li>
            ))}
          </ul>
        </div>
      ) : null}
      {outcome.failed.length > 0 ? (
        <div className='flex flex-col items-start gap-2 text-sm'>
          <p>{t('failed')}</p>
          <ul className='list-disc pl-5'>
            {outcome.failed.map((one) => (
              <li key={one.asin}>
                {one.title}: {t(errorMessageKey(one.error))}
              </li>
            ))}
          </ul>
          <Button variant='outline' onClick={onRetry}>
            {t('again')}
          </Button>
        </div>
      ) : null}
      <Link to='/library' className='rounded-sm touch-link text-sm font-medium text-primary underline underline-offset-4 focus-ring'>
        {t('toLibrary')}
      </Link>
    </div>
  );
}
