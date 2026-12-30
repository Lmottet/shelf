import { useTranslation } from 'react-i18next';

import type { Tag } from '@shelf/contract/model';

import { isNarrowed, type Criteria } from './criteria';
import { useActiveFilters } from './use-active-filters';

/** How many a list shows, and that with what was asked for, to head the list kept beside a book. */
export function useListWords(criteria: Criteria, tags: readonly Tag[], shown: number, listed: number) {
  const { t } = useTranslation('library');
  const filters = useActiveFilters(criteria, tags);
  const count = isNarrowed(criteria) ? t('countMatching', { shown, count: listed }) : t('count', { count: shown });
  const summary = [count, criteria.q?.trim() ? t('quoted', { q: criteria.q.trim() }) : null, ...filters.map((filter) => filter.name)]
    .filter(Boolean)
    .join(' · ');
  return { count, summary };
}
