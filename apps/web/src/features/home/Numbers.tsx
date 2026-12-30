import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Badge, YearGoal } from '@shelf/contract/model';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { today } from '@/domain/library-item/item';
import { useOwnBadges, useOwnStats } from '@/domain/library-item/queries';
import { isRecent } from '@/domain/library-item/reading';
import { useLanguage } from '@/libs/i18n';
import { useQuietLines } from '@/libs/quiet-lines';

const link = 'flex flex-col gap-1 rounded-sm focus-ring hover:underline';
const figure = 'tabular text-2xl font-semibold';

function Goal({ goal, isJustReached }: Readonly<{ goal: YearGoal; isJustReached: boolean }>) {
  const { t } = useTranslation('home');
  const number = new Intl.NumberFormat(useLanguage());
  return (
    <div className='flex flex-col gap-1'>
      <Link to='/stats' className={link}>
        <span className={figure}>{t('numbers.goalOf', { progress: number.format(goal.progress), target: number.format(goal.target) })}</span>{' '}
        <span className='text-sm text-muted-foreground'>{t(goal.unit === 'books' ? 'numbers.books' : 'numbers.pages', { count: goal.target })}</span>
      </Link>
      <div aria-hidden className='h-1.5 w-36 overflow-hidden rounded-full bg-primary-soft'>
        <div className='h-full rounded-full bg-primary' style={{ width: `${Math.min(100, (goal.progress / goal.target) * 100)}%` }} />
      </div>
      {isJustReached ? <p className='text-sm'>{t('numbers.goalReached')}</p> : null}
    </div>
  );
}

/** A Badge earned today or yesterday that the app has a name for. A reached goal says so by the goal. */
function useNewBadges(badges: readonly Badge[]) {
  const { t, i18n } = useTranslation('domain');
  const named = badges
    .filter((badge) => badge.key !== 'reading_goal_reached' && isRecent(badge.earned_on) && i18n.exists(`domain:badge.${badge.key}`))
    .map((badge) => ({ id: `badge:${badge.key}:${badge.earned_on}`, name: t(`badge.${badge.key}`) }));
  const unseen = useQuietLines(named.map((badge) => badge.id));
  return named.filter((badge) => unseen.includes(badge.id));
}

/** At most two numbers: the year's goal if one is set, and the Streak if it is alive. */
export function Numbers() {
  const { t } = useTranslation('home');
  const year = Number(today().slice(0, 4));
  const stats = useOwnStats(year);
  const badges = useOwnBadges();
  const goal = stats.data?.goal ?? null;
  const streak = badges.data?.streak.current ?? 0;
  const newBadges = useNewBadges(badges.data?.badges ?? []);
  const [goalLine] = useQuietLines(isRecent(goal?.reached_on) ? [`goal:${year}`] : []);

  if (stats.isPending || badges.isPending) return <Loading />;
  const hasNumbers = goal !== null || streak > 0 || newBadges.length > 0;
  if (!hasNumbers && !stats.isLoadingError && !badges.isLoadingError) return null;

  return (
    <section aria-label={t('numbers.label')} className='flex flex-col gap-3 rounded-2xl border bg-card p-3.5 shadow-sm sm:p-5'>
      <div className='flex flex-wrap gap-x-10 gap-y-3'>
        {goal ? <Goal goal={goal} isJustReached={goalLine !== undefined} /> : null}
        {streak > 0 ? (
          <Link to='/stats' className={link}>
            <span className={figure}>{streak}</span> <span className='text-sm text-muted-foreground'>{t('numbers.streak', { count: streak })}</span>
          </Link>
        ) : null}
      </div>
      {newBadges.map((badge) => (
        <p key={badge.id} className='text-sm'>
          {t('numbers.newBadge', { name: badge.name })}
        </p>
      ))}
      {stats.isLoadingError ? <LoadFailure error={stats.error} onRetry={() => void stats.refetch()} /> : null}
      {badges.isLoadingError ? <LoadFailure error={badges.error} onRetry={() => void badges.refetch()} /> : null}
    </section>
  );
}
