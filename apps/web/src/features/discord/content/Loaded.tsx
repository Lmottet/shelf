import type { ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { LoadFailure } from '@/components/feedback/LoadFailure';

/** What `children` makes of a list, once it is read. */
export function Loaded<Data>({ query, children }: Readonly<{ query: UseQueryResult<Data>; children: (data: Data) => ReactNode }>) {
  const { t } = useTranslation('discord');
  if (query.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (query.isLoadingError) return <LoadFailure error={query.error} onRetry={() => void query.refetch()} />;
  return <>{children(query.data)}</>;
}
