import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { LibraryStats } from '@shelf/contract/model';

import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

import { currentYear, type YearChoice } from './year';

/** The years to offer: those with something recorded, the current one, and the one shown. */
function useYears(stats: LibraryStats | undefined, shown: number | null) {
  // Kept while another year loads, so that the choice does not shrink under the pointer.
  const [active, setActive] = useState<number[]>([]);
  if (stats && stats.active_years.join(',') !== active.join(',')) setActive(stats.active_years);
  const years = new Set([...active, currentYear(), ...(shown === null ? [] : [shown])]);
  return [...years].toSorted((a, b) => b - a);
}

export function YearSelect({
  year,
  stats,
  onChoose,
}: Readonly<{ year: number | null; stats: LibraryStats | undefined; onChoose: (choice: YearChoice) => void }>) {
  const { t } = useTranslation('stats');
  const years = useYears(stats, year);
  return (
    <NativeSelect
      aria-label={t('year')}
      className='tabular pointer-coarse:pr-8 pointer-coarse:pl-2.5'
      value={year ?? 'all'}
      onChange={(event) => {
        const chosen = event.target.value === 'all' ? 'all' : Number(event.target.value);
        onChoose(chosen === currentYear() ? undefined : chosen);
      }}
    >
      {years.map((option) => (
        <NativeSelectOption key={option} value={option}>
          {option}
        </NativeSelectOption>
      ))}
      <NativeSelectOption value='all'>{t('allTime')}</NativeSelectOption>
    </NativeSelect>
  );
}
