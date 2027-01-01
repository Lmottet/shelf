import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { useOwnFinished } from '@/domain/library-item/queries';
import { FinishedGroups } from '@/features/stats-view/Finished';

/** A way to the latest year before this one with a finished book, so that January does not open on nothing. */
function LastYear({ before, finished }: Readonly<{ before: number; finished: readonly { finished_on?: string | null }[] }>) {
  const { t } = useTranslation('stats');
  const years = finished.map((one) => Number(one.finished_on?.slice(0, 4))).filter((year) => year > 0 && year < before);
  if (years.length === 0) return null;
  const year = Math.max(...years);
  return (
    <Link to='/stats' search={{ year }} className='rounded-sm touch-link text-primary underline underline-offset-4 focus-ring'>
      {t('books.seeYear', { year })}
    </Link>
  );
}

/** Nothing finished in what is shown: a first book is invited, another year's absence only said. */
function NoBooks({ year }: Readonly<{ year: number | null }>) {
  const { t } = useTranslation('stats');
  // Whether a book was ever finished, undated ones included.
  const ever = useOwnFinished(null, { enabled: year !== null });

  return (
    <Loaded query={ever}>
      {(held) =>
        year !== null && held.length > 0 ? (
          <div className='flex flex-col items-start gap-2'>
            <p>{t('books.noneInYear', { year })}</p>
            <LastYear before={year} finished={held} />
          </div>
        ) : (
          <div className='flex flex-col items-start gap-2'>
            <p>{t('books.never')}</p>
            <Link to='/library' className='rounded-sm touch-link text-primary underline underline-offset-4 focus-ring'>
              {t('books.toLibrary')}
            </Link>
          </div>
        )
      }
    </Loaded>
  );
}

/** The books you finished, one entry per Reading. */
export function Finished({ year }: Readonly<{ year: number | null }>) {
  const finished = useOwnFinished(year);
  return (
    <Loaded query={finished}>
      {(readings) => (readings.length === 0 ? <NoBooks year={year} /> : <FinishedGroups readings={readings} year={year} />)}
    </Loaded>
  );
}
