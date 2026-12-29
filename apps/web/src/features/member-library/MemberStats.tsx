import { useTranslation } from 'react-i18next';

import { useSpoilers } from '@/components/base/spoilers';
import { Loaded } from '@/components/feedback/Loaded';
import { useMemberBadges, useMemberFinished, useMemberStats } from '@/domain/library-item/member';
import { Figures } from '@/features/stats-view/Figures';
import { FinishedGroups } from '@/features/stats-view/Finished';
import { GoalProgress } from '@/features/stats-view/GoalProgress';
import { HowYouRead } from '@/features/stats-view/HowYouRead';
import { Milestones } from '@/features/stats-view/Milestones';
import { statsCard, StatsColumns } from '@/features/stats-view/StatsColumns';
import { currentYear, type YearChoice } from '@/features/stats-view/year';
import { YearSelect } from '@/features/stats-view/YearSelect';

/** A member's stats and Badges, read-only: nothing to set, and no quiet line. */
export function MemberStats({
  libraryId,
  choice,
  onChoose,
}: Readonly<{ libraryId: string; choice: YearChoice; onChoose: (choice: YearChoice) => void }>) {
  const { t } = useTranslation(['stats', 'memberLibrary']);
  const badges = useMemberBadges(libraryId);
  const ever = useMemberStats(libraryId, null);
  return ever.data?.books_finished === 0 && badges.data?.badges.length === 0 ? (
    <p>{t('memberLibrary:noStats')}</p>
  ) : (
    <Stats libraryId={libraryId} choice={choice} onChoose={onChoose} />
  );
}

function Stats({ libraryId, choice, onChoose }: Readonly<{ libraryId: string; choice: YearChoice; onChoose: (choice: YearChoice) => void }>) {
  const { t } = useTranslation('stats');
  const year = choice === 'all' ? null : (choice ?? currentYear());
  const stats = useMemberStats(libraryId, year);
  const badges = useMemberBadges(libraryId);
  const spoilers = useSpoilers();
  const held = stats.data;
  const isBare = held !== undefined && held.goal == null && held.books_finished === 0 && held.pages_read === 0;

  return (
    <div className='flex flex-col gap-5'>
      <div>
        <YearSelect year={year} stats={held} onChoose={onChoose} />
      </div>
      <StatsColumns
        isBare={isBare}
        figures={
          <Loaded query={stats}>
            {({ goal, ...figures }) => {
              const hasFigures = figures.books_finished > 0 || figures.pages_read > 0;
              if (!goal && !hasFigures) return null;
              return (
                <div className={`flex flex-col gap-4 ${statsCard}`}>
                  {year !== null && goal ? (
                    <section aria-label={t('goal.title', { year })} className='flex flex-col gap-2'>
                      <h2 className='text-sm font-medium text-muted-foreground'>{t('goal.title', { year })}</h2>
                      <GoalProgress goal={goal} />
                    </section>
                  ) : null}
                  {hasFigures ? <Figures key={year ?? 'all'} stats={{ ...figures, goal }} isByMonth={year !== null} /> : null}
                </div>
              );
            }}
          </Loaded>
        }
        books={<Books libraryId={libraryId} year={year} />}
        rest={
          <>
            <Loaded query={badges}>{(all) => <Milestones held={all} isTheirs />}</Loaded>
            {held ? <HowYouRead stats={held} spoilers={spoilers} /> : null}
          </>
        }
      />
    </div>
  );
}

function Books({ libraryId, year }: Readonly<{ libraryId: string; year: number | null }>) {
  const { t } = useTranslation('stats');
  const finished = useMemberFinished(libraryId, year);
  return (
    <Loaded query={finished}>
      {(readings) => {
        if (readings.length > 0) return <FinishedGroups readings={readings} year={year} libraryId={libraryId} />;
        return year === null ? null : <p>{t('books.noneInYear', { year })}</p>;
      }}
    </Loaded>
  );
}
