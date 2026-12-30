import type { ReactNode } from 'react';

import { cn } from '@/utils/cn';

export const statsCard = 'rounded-2xl border bg-card p-5 shadow-sm';

/**
 * A phone reads down in the page's order, the Streak and Badges before the books; from 1024px the
 * books stand beside the rest. `isBare`: no goal and no figure, so one column, and nothing is left
 * alone beside the books' line.
 */
export function StatsColumns({
  isBare,
  figures,
  milestones,
  books,
  rest,
}: Readonly<{ isBare: boolean; figures: ReactNode; milestones: ReactNode; books: ReactNode; rest: ReactNode }>) {
  /** Its place from 1024px: a column of its own, or in the one column. */
  const side = (row: string) => cn('flex min-w-0 flex-col gap-4 empty:hidden', isBare ? 'max-w-[21.25rem]' : `lg:col-start-1 ${row}`);
  return (
    <div className={cn('grid items-start gap-x-10 gap-y-4', !isBare && 'lg:grid-cols-[21.25rem_minmax(0,1fr)] lg:grid-rows-[auto_auto_1fr]')}>
      <div className={cn('min-w-0 empty:hidden', !isBare && 'lg:col-start-1 lg:row-start-1')}>{figures}</div>
      <div className={side('lg:row-start-2')}>{milestones}</div>
      <div className={cn('min-w-0 py-1', !isBare && 'lg:col-start-2 lg:row-span-3 lg:row-start-1')}>{books}</div>
      <div className={side('lg:row-start-3')}>{rest}</div>
    </div>
  );
}
