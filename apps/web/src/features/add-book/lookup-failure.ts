import { useTranslation } from 'react-i18next';

import { ApiError, errorMessageKey } from '@shelf/shared';

/** What to say of a lookup that failed; a refusal for too many says how long to wait. */
export function useLookupFailure() {
  const { t } = useTranslation(['addBook', 'errors']);
  return (error: unknown) => {
    if (!(error instanceof ApiError && error.status === 429)) return t(errorMessageKey(error));
    const seconds = error.retryAfter;
    if (seconds === undefined) return t('tooManySoon');
    return seconds < 90 ? t('tooMany_seconds', { count: seconds }) : t('tooMany_minutes', { count: Math.ceil(seconds / 60) });
  };
}
