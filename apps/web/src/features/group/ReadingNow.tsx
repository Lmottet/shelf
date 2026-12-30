import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useReadingNow } from '@/domain/library-item/member';
import { BeingRead } from '@/features/library-item/BeingRead';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useYours } from '@/features/library-item/yours';
import { useReturnToOpened } from '@/features/shelves/use-return-to-opened';

import { readingId } from './book-link';
import { ReadingBeside } from './GroupBeside';

const heading = 'font-serif text-2xl font-semibold tracking-tight';

/** The other members with a book open, by person. Not shown when nobody has one. */
export function ReadingNow() {
  const { t } = useTranslation('group');
  const reading = useReadingNow();
  const yoursOf = useYours();
  const { keep } = useBeside();
  const remember = useReturnToOpened(reading.data !== undefined);

  if (reading.data?.length === 0) return null;
  let shown = <Loading />;
  if (reading.isLoadingError) shown = <LoadFailure error={reading.error} onRetry={() => void reading.refetch()} />;
  else if (reading.data) {
    shown = (
      <ul className='flex flex-col gap-4'>
        {reading.data.map((person) => (
          <li key={person.library_id} className='flex flex-col gap-3 rounded-2xl border bg-card p-4 shadow-sm sm:p-5'>
            <h3 className='font-semibold wrap-anywhere'>
              <Link
                to='/libraries/$libraryId'
                params={{ libraryId: person.library_id }}
                className='rounded-sm focus-ring hover:underline max-sm:inline-block max-sm:py-2'
              >
                {person.user.display_name}
              </Link>
            </h3>
            <ul className='grid gap-4 md:grid-cols-2'>
              {person.books.map((book) => (
                <BeingRead
                  key={book.item_id}
                  edition={book.edition}
                  progress={book.progress}
                  libraryId={person.library_id}
                  yours={yoursOf(book.edition.id)}
                  linkId={readingId(book.item_id)}
                  onOpen={() => {
                    remember(readingId(book.item_id));
                    keep(<ReadingBeside />, '/books/');
                  }}
                />
              ))}
            </ul>
          </li>
        ))}
      </ul>
    );
  }
  return (
    <section className='flex min-w-0 flex-col gap-4 lg:col-start-1'>
      <h2 className={heading}>{t('readingNow')}</h2>
      <OwnItemsFailure />
      {shown}
    </section>
  );
}
