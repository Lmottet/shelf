import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { useOwnBadges, useOwnStats } from '@/domain/library-item/queries';
import { Figures } from '@/features/stats-view/Figures';
import { HowYouRead } from '@/features/stats-view/HowYouRead';
import { Milestones } from '@/features/stats-view/Milestones';
import { statsCard, StatsColumns } from '@/features/stats-view/StatsColumns';
import { currentYear, type YearChoice } from '@/features/stats-view/year';
import { YearSelect } from '@/features/stats-view/YearSelect';
import { cn } from '@/utils/cn';

import { Finished } from './Finished';
import { Goal } from './Goal';

/** How your reading year is going, what you read, and your Reading goal. */
export function StatsPage({ choice, onChoose }: Readonly<{ choice: YearChoice; onChoose: (choice: YearChoice) => void }>) {
  const { t } = useTranslation('stats');
  const year = choice === 'all' ? null : (choice ?? currentYear());
  const stats = useOwnStats(year);
  const badges = useOwnBadges();
  // No goal and no figure: one column, so that the way to set a goal is not left alone beside the books' line.
  const held = stats.data;
  const isBare = held !== undefined && held.goal == null && held.books_finished === 0 && held.pages_read === 0;

  return (
    <div className='flex flex-col gap-5'>
      <div className='flex flex-wrap items-center gap-x-5 gap-y-2'>
        <PageTitle>{t('title')}</PageTitle>
        <YearSelect year={year} stats={stats.data} onChoose={onChoose} />
      </div>

      <StatsColumns
        isBare={isBare}
        figures={
          <Loaded query={stats}>
            {(held) => {
              const hasFigures = held.books_finished > 0 || held.pages_read > 0;
              if (year === null && !hasFigures) return null;
              return (
                // With nothing to frame, the way to set a goal stands on its own.
                <div className={cn('flex flex-col gap-4 empty:hidden', (held.goal != null || hasFigures) && statsCard)}>
                  {year === null ? null : <Goal key={year} year={year} goal={held.goal ?? null} />}
                  {hasFigures ? <Figures key={year ?? 'all'} stats={held} isByMonth={year !== null} /> : null}
                </div>
              );
            }}
          </Loaded>
        }
        books={<Finished year={year} />}
        rest={
          <>
            <Loaded query={badges}>{(held) => <Milestones held={held} />}</Loaded>
            {stats.data ? <HowYouRead stats={stats.data} /> : null}
          </>
        }
      />
    </div>
  );
}
