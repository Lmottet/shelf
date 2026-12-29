import { useTranslation } from 'react-i18next';

import type { Tag } from '@shelf/contract/model';

import type { Criteria } from './criteria';

/** The values with `value` added, or taken out; none is left out of the address. */
export function toggled<T>(values: readonly T[] | undefined, value: T): T[] | undefined {
  const next = values?.includes(value) ? values.filter((one) => one !== value) : [...(values ?? []), value];
  return next.length > 0 ? next : undefined;
}

/** The filters in use, each with its name and what the criteria become without it. */
export function useActiveFilters(criteria: Criteria, tags: readonly Tag[]): { key: string; name: string; without: Criteria }[] {
  const { t } = useTranslation(['library', 'domain']);
  return [
    ...(criteria.status ?? []).map((status) => ({
      key: status,
      name: t(`domain:readingStatus.${status}`),
      without: { status: toggled(criteria.status, status) },
    })),
    ...(criteria.own ?? []).map((own) => ({ key: own, name: t(`toolbar.${own}`), without: { own: toggled(criteria.own, own) } })),
    ...(criteria.others ? [{ key: 'others', name: t('toolbar.others'), without: { others: undefined } }] : []),
    ...(criteria.lent ? [{ key: 'lent', name: t('toolbar.lent'), without: { lent: undefined } }] : []),
    ...tags
      .filter((tag) => criteria.tags?.includes(tag.id))
      .map((tag) => ({ key: tag.id, name: tag.name, without: { tags: toggled(criteria.tags, tag.id) } })),
    ...(criteria.format ?? []).map((format) => ({
      key: format,
      name: t(`domain:format.${format}`),
      without: { format: toggled(criteria.format, format) },
    })),
  ];
}
