import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

/** A name with how many books it holds, which tells apart two that read alike. */
export function WithCount({ books, children }: Readonly<{ books: number; children: ReactNode }>) {
  const { t } = useTranslation('adminCatalogue');
  return (
    <div className='flex items-baseline justify-between gap-3'>
      <div className='min-w-0 flex-1'>{children}</div>
      <span className='tabular shrink-0 text-sm text-muted-foreground'>{t('books_count', { count: books })}</span>
    </div>
  );
}
