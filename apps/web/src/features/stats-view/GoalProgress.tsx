import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { YearGoal } from '@shelf/contract/model';

import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatDay } from '@/utils/format';

/** How far a year's goal is, in words and as a bar. Nothing says whether you are behind. */
export function GoalProgress({ goal, children }: Readonly<{ goal: YearGoal; children?: ReactNode }>) {
  const { t } = useTranslation('stats');
  const language = useLanguage();
  const isReached = goal.progress >= goal.target;
  const number = new Intl.NumberFormat(language);

  return (
    <div className='flex flex-col gap-2'>
      <p className='flex flex-wrap items-baseline gap-x-2'>
        <span className='tabular text-3xl font-semibold'>
          {t('goal.of', { progress: number.format(goal.progress), target: number.format(goal.target) })}
        </span>
        <span className='text-sm text-muted-foreground'>{t(goal.unit === 'books' ? 'goal.books' : 'goal.pages', { count: goal.target })}</span>
      </p>
      <div aria-hidden className={cn('h-2 overflow-hidden rounded-full', isReached ? 'bg-highlight-soft' : 'bg-primary-soft')}>
        <div
          className={cn('h-full rounded-full', isReached ? 'bg-highlight' : 'bg-primary')}
          style={{ width: `${Math.min(100, (goal.progress / goal.target) * 100)}%` }}
        />
      </div>
      {goal.reached_on ? (
        <p className='text-sm text-muted-foreground'>{t('goal.reachedOn', { date: formatDay(goal.reached_on, language) })}</p>
      ) : null}
      {children}
    </div>
  );
}
