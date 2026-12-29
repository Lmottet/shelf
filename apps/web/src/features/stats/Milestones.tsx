import { useTranslation } from 'react-i18next';

import type { Badge, Streak } from '@shelf/contract/model';

import { Loaded } from '@/components/feedback/Loaded';
import { useOwnBadges } from '@/domain/library-item/queries';
import { isRecent } from '@/domain/library-item/reading';
import { useLanguage } from '@/libs/i18n';
import { useQuietLines } from '@/libs/quiet-lines';
import { formatDay } from '@/utils/format';

const card = 'rounded-2xl border bg-card p-5 shadow-sm';
const heading = 'mb-2 font-serif text-2xl font-semibold tracking-tight';

/** The Streak while it is alive, and the longest as a record. A broken one goes unsaid. */
function StreakCard({ streak }: Readonly<{ streak: Streak }>) {
  const { t } = useTranslation('stats');
  if (streak.current === 0 && streak.longest === 0) return null;
  return (
    <section className={card}>
      <h2 className={heading}>{t('streak.title')}</h2>
      {streak.current > 0 ? (
        <p className='flex items-baseline gap-2'>
          <span className='tabular text-3xl font-semibold'>{streak.current}</span> <span>{t('streak.current', { count: streak.current })}</span>
        </p>
      ) : null}
      {streak.longest > 0 ? <p className='text-sm text-muted-foreground'>{t('streak.longest', { count: streak.longest })}</p> : null}
    </section>
  );
}

const lineId = (badge: Badge) => `badge:${badge.key}:${badge.earned_on}`;

/** The Badges earned that the app has a name for, newest first. */
function Badges({ badges }: Readonly<{ badges: readonly Badge[] }>) {
  const { t, i18n } = useTranslation(['stats', 'domain']);
  const language = useLanguage();
  const known = badges.filter((badge) => i18n.exists(`domain:badge.${badge.key}`)).toSorted((a, b) => b.earned_on.localeCompare(a.earned_on));
  // A reached goal says so by the goal.
  const unseen = useQuietLines(
    known.filter((badge) => badge.key !== 'reading_goal_reached' && isRecent(badge.earned_on)).map((badge) => lineId(badge)),
  );

  if (known.length === 0) return null;
  return (
    <section className={card}>
      <h2 className={heading}>{t('badges.title')}</h2>
      <ul className='grid grid-cols-2 gap-x-4 gap-y-3'>
        {known.map((badge) => (
          <li key={`${badge.key}:${badge.year ?? ''}`} className='min-w-0'>
            <p className='text-sm font-semibold'>
              {t(`domain:badge.${badge.key}`)}
              {badge.year == null ? null : ` (${badge.year})`}
            </p>
            <p className='tabular text-xs text-muted-foreground'>{formatDay(badge.earned_on, language)}</p>
            {unseen.includes(lineId(badge)) ? <p className='text-xs'>{t('badges.new')}</p> : null}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Your Streak and Badges, over your whole history whatever year is shown. */
export function Milestones() {
  const badges = useOwnBadges();
  return (
    <Loaded query={badges}>
      {(held) => (
        <>
          <StreakCard streak={held.streak} />
          <Badges badges={held.badges} />
        </>
      )}
    </Loaded>
  );
}
