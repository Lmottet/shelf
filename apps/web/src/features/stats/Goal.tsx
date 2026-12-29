import { useRef, useState } from 'react';

import { Pencil } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { YearGoal } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';
import { isRecent } from '@/domain/library-item/reading';
import { useLanguage } from '@/libs/i18n';
import { useQuietLines } from '@/libs/quiet-lines';
import { cn } from '@/utils/cn';
import { formatDay } from '@/utils/format';

import { GoalDialog } from './GoalDialog';
import { currentYear } from './year';

/** How far a year's goal is, in words and as a bar. Nothing says whether you are behind. */
function Progress({ year, goal }: Readonly<{ year: number; goal: YearGoal }>) {
  const { t } = useTranslation('stats');
  const language = useLanguage();
  const [justReached] = useQuietLines(isRecent(goal.reached_on) ? [`goal:${year}`] : []);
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
      {justReached ? <p className='text-sm'>{t('goal.justReached')}</p> : null}
    </div>
  );
}

/** The year's Reading goal, or the way to set one: offered for this year, discreet for another. */
export function Goal({ year, goal }: Readonly<{ year: number; goal: YearGoal | null }>) {
  const { t } = useTranslation('stats');
  const [isOpen, setIsOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const isCurrent = year === currentYear();
  const open = () => {
    setIsOpen(true);
  };

  return (
    <section aria-label={t('goal.title', { year })} className='flex flex-col gap-2'>
      {goal ? (
        <>
          <div className='flex items-center justify-between gap-2'>
            <h2 className='text-sm font-medium text-muted-foreground'>{t('goal.title', { year })}</h2>
            <Button ref={triggerRef} type='button' variant='ghost' size='sm' className='-my-1 max-sm:h-11' onClick={open}>
              <Pencil aria-hidden />
              {t('goal.edit')}
            </Button>
          </div>
          <Progress year={year} goal={goal} />
        </>
      ) : (
        <Button
          ref={triggerRef}
          type='button'
          variant={isCurrent ? 'outline' : 'link'}
          size={isCurrent ? 'default' : 'sm'}
          className={cn('self-start max-sm:h-11', !isCurrent && 'px-0 text-muted-foreground')}
          onClick={open}
        >
          {isCurrent ? t('goal.set') : t('goal.addPast', { year })}
        </Button>
      )}
      <GoalDialog
        year={year}
        goal={goal}
        isOpen={isOpen}
        onClose={() => {
          setIsOpen(false);
        }}
        // Setting or removing a goal swaps the button that opened the dialog.
        returnFocus={() => triggerRef.current?.focus()}
      />
    </section>
  );
}
