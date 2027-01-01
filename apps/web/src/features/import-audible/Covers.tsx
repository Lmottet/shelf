import type { UseMutationResult } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';

import { Progress } from './Progress';

/** The search for the covers of imported books: how far it is, then what it found. */
export function Covers({ search, done }: Readonly<{ search: UseMutationResult<number, Error, readonly string[]>; done: number }>) {
  const { t } = useTranslation(['importAudible', 'errors']);
  if (search.isPending) {
    const total = search.variables.length;
    return <Progress label={t('finding', { done, total })} value={done} max={total} hint={t('findingHint')} />;
  }
  if (search.error) {
    return <ErrorAlert>{`${t(errorMessageKey(search.error))} ${t('findingFailed')}`}</ErrorAlert>;
  }
  if (search.data === undefined) return null;
  return <p role='status'>{t('covers', { count: search.data })}</p>;
}
