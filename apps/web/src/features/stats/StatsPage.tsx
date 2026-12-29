import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { LibraryStats } from '@shelf/contract/model';

import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useOwnStats } from '@/domain/library-item/queries';
import { cn } from '@/utils/cn';

import { Figures } from './Figures';
import { Finished } from './Finished';
import { Goal } from './Goal';
import { HowYouRead } from './HowYouRead';
import { Milestones } from './Milestones';
import { currentYear, type YearChoice } from './year';

const card = 'rounded-2xl border bg-card p-5 shadow-sm';

/** The years to offer: those with something recorded, the current one, and the one shown. */
function useYears(stats: LibraryStats | undefined, shown: number | null) {
  // Kept while another year loads, so that the choice does not shrink under the pointer.
  const [active, setActive] = useState<number[]>([]);
  if (stats && stats.active_years.join(',') !== active.join(',')) setActive(stats.active_years);
  const years = new Set([...active, currentYear(), ...(shown === null ? [] : [shown])]);
  return [...years].toSorted((a, b) => b - a);
}

/** How your reading year is going, what you read, and your Reading goal. */
export function StatsPage({ choice, onChoose }: Readonly<{ choice: YearChoice; onChoose: (choice: YearChoice) => void }>) {
  const { t } = useTranslation('stats');
  const year = choice === 'all' ? null : (choice ?? currentYear());
  const stats = useOwnStats(year);
  const years = useYears(stats.data, year);
  // No goal and no figure: one column, so that the way to set a goal is not left alone beside the books' line.
  const held = stats.data;
  const isBare = held !== undefined && held.goal == null && held.books_finished === 0 && held.pages_read === 0;

  return (
    <div className='flex flex-col gap-5'>
      <div className='flex flex-wrap items-center gap-x-5 gap-y-2'>
        <PageTitle>{t('title')}</PageTitle>
        <NativeSelect
          aria-label={t('year')}
          className='tabular max-sm:h-11'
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
      </div>

      {/* A phone reads down in the page's order; from 1024px the books stand beside the rest. */}
      <div className={cn('grid items-start gap-x-10 gap-y-4', !isBare && 'lg:grid-cols-[21.25rem_minmax(0,1fr)] lg:grid-rows-[auto_1fr]')}>
        <div className={cn('min-w-0 empty:hidden', !isBare && 'lg:col-start-1 lg:row-start-1')}>
          <Loaded query={stats}>
            {(held) => {
              const hasFigures = held.books_finished > 0 || held.pages_read > 0;
              if (year === null && !hasFigures) return null;
              return (
                // With nothing to frame, the way to set a goal stands on its own.
                <div className={cn('flex flex-col gap-4 empty:hidden', (held.goal != null || hasFigures) && card)}>
                  {year === null ? null : <Goal key={year} year={year} goal={held.goal ?? null} />}
                  {hasFigures ? <Figures key={year ?? 'all'} stats={held} isByMonth={year !== null} /> : null}
                </div>
              );
            }}
          </Loaded>
        </div>
        <div className={cn('min-w-0 py-1', !isBare && 'lg:col-start-2 lg:row-span-2 lg:row-start-1')}>
          <Finished year={year} />
        </div>
        <div className={cn('flex min-w-0 flex-col gap-4', isBare ? 'max-w-[21.25rem]' : 'lg:col-start-1 lg:row-start-2')}>
          <Milestones />
          {stats.data ? <HowYouRead stats={stats.data} /> : null}
        </div>
      </div>
    </div>
  );
}
