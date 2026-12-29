import { useRef, useState } from 'react';

import { Pencil } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { YearGoal } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';
import { isRecent } from '@/domain/library-item/reading';
import { GoalProgress } from '@/features/stats-view/GoalProgress';
import { currentYear } from '@/features/stats-view/year';
import { useQuietLines } from '@/libs/quiet-lines';
import { cn } from '@/utils/cn';

import { GoalDialog } from './GoalDialog';

/** How far the goal is, with a quiet line the first time it shows as just reached. */
function Progress({ year, goal }: Readonly<{ year: number; goal: YearGoal }>) {
  const { t } = useTranslation('stats');
  const [justReached] = useQuietLines(isRecent(goal.reached_on) ? [`goal:${year}`] : []);
  return <GoalProgress goal={goal}>{justReached ? <p className='text-sm'>{t('goal.justReached')}</p> : null}</GoalProgress>;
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
