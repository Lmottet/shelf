import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Loaded } from '@/components/feedback/Loaded';
import { useOwnFinished } from '@/domain/library-item/queries';
import { FinishedGroups } from '@/features/stats-view/Finished';

/** Nothing finished in what is shown: a first book is invited, another year's absence only said. */
function NoBooks({ year }: Readonly<{ year: number | null }>) {
  const { t } = useTranslation('stats');
  // Whether a book was ever finished, undated ones included.
  const ever = useOwnFinished(null, { enabled: year !== null });

  return (
    <Loaded query={ever}>
      {(held) =>
        year !== null && held.length > 0 ? (
          <p>{t('books.noneInYear', { year })}</p>
        ) : (
          <div className='flex flex-col items-start gap-2'>
            <p>{t('books.never')}</p>
            <Link to='/library' className='rounded-sm text-primary underline underline-offset-4 focus-ring max-sm:py-2'>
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
