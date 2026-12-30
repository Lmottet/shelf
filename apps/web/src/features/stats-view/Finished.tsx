import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { FinishedReading } from '@shelf/contract/model';

import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { Rating } from '@/features/library-item/Rating';
import { useLanguage } from '@/libs/i18n';
import { formatDayAndMonth, formatMonth } from '@/utils/format';

function Entry({ reading, libraryId }: Readonly<{ reading: FinishedReading; libraryId?: string }>) {
  const language = useLanguage();
  const { edition, finished_on: day, rating } = reading;
  const authors = authorNames(edition.authors);
  const search = libraryId ? { with: libraryId } : {};

  return (
    <li className='flex min-w-0 gap-3 border-b py-2.5'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link to='/books/$editionId' params={{ editionId: edition.id }} search={search} tabIndex={-1} aria-hidden className='self-start'>
        <Cover size='xs' title={edition.title} src={edition.cover_url} seed={edition.id} />
      </Link>
      <div className='flex min-w-0 flex-col items-start justify-center'>
        <h3 className='max-w-full font-serif text-lg leading-snug font-semibold wrap-anywhere'>
          <Link
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            search={search}
            className='block rounded-sm focus-ring hover:underline max-sm:py-1'
          >
            {edition.title}
          </Link>
        </h3>
        {authors ? <p className='max-w-full text-sm wrap-anywhere text-muted-foreground'>{authors}</p> : null}
        <div className='flex flex-wrap items-center gap-x-2'>
          {day ? (
            <span className='tabular text-sm text-muted-foreground'>
              {formatDayAndMonth(Number(day.slice(5, 7)), Number(day.slice(8, 10)), language)}
            </span>
          ) : null}
          {rating ? <Rating rating={rating} isTheirs={libraryId !== undefined} /> : null}
        </div>
      </div>
    </li>
  );
}

/** The books by month, or by year for all time, in the order the API gives them; undated ones last. */
export function FinishedGroups({
  readings,
  year,
  libraryId,
}: Readonly<{ readings: readonly FinishedReading[]; year: number | null; libraryId?: string }>) {
  const { t } = useTranslation('stats');
  const language = useLanguage();
  const groups = new Map<string, FinishedReading[]>();
  for (const reading of readings) {
    const key = reading.finished_on?.slice(0, year === null ? 4 : 7) ?? '';
    const held = groups.get(key);
    if (held) held.push(reading);
    else groups.set(key, [reading]);
  }
  const name = (key: string) => {
    if (!key) return t('books.noDate');
    return year === null ? key : formatMonth(Number(key.slice(5, 7)), language);
  };

  return (
    <div className='flex flex-col gap-6'>
      {[...groups]
        .toSorted(([a], [b]) => b.localeCompare(a))
        .map(([key, held]) => (
          <section key={key}>
            <h2 className='font-serif text-2xl font-semibold tracking-tight first-letter:uppercase'>{name(key)}</h2>
            <ul className='mt-1 grid gap-x-6 sm:grid-cols-2'>
              {held.map((reading) => (
                <Entry key={reading.reading_id} reading={reading} libraryId={libraryId} />
              ))}
            </ul>
          </section>
        ))}
    </div>
  );
}
