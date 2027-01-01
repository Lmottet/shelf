import { Fragment } from 'react';

import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, SeriesPage as Series } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { Loaded } from '@/components/feedback/Loaded';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { positionOf } from '@/domain/series/position';
import { useSeries } from '@/domain/series/queries';
import { BookRow } from '@/features/library-item/BookRow';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { languageName } from '@/utils/format';

import { LanguageFilter } from './LanguageFilter';
import { inLanguage, languagesOf } from './rows';
import { SeriesBeside } from './SeriesBeside';
import { SeriesName } from './SeriesName';

const route = getRouteApi('/_authenticated/_frame/series/$seriesId');

function Authors({ authors }: Readonly<{ authors: Edition['authors'] }>) {
  if (authors.length === 0) return null;
  return (
    <p className='max-w-full text-sm wrap-anywhere'>
      {authors.map((author, index) => (
        <Fragment key={author.id}>
          {index > 0 ? ', ' : null}
          <Link to='/authors/$authorId' params={{ authorId: author.id }} className='rounded-sm touch-link focus-ring hover:underline'>
            {author.name}
          </Link>
        </Fragment>
      ))}
    </p>
  );
}

function Books({ series }: Readonly<{ series: Series }>) {
  const { t } = useTranslation(['series', 'domain']);
  const language = useLanguage();
  const search = route.useSearch();
  const navigate = route.useNavigate();
  const open = useOpenFromList(true);

  const codes = languagesOf(series.rows);
  // A language the Series doesn't have, or its only one, filters nothing.
  const picked = codes.length > 1 && codes.includes(search.language ?? '') ? search.language : undefined;
  const facts = (edition: Edition) => [
    edition.publication_year,
    edition.language ? languageName(edition.language, language) : null,
    t(formatLabelKey(edition.format)),
  ];

  return (
    <>
      <SeriesName id={series.id} name={series.name} />
      {series.rows.length === 0 ? (
        <p>{t('empty')}</p>
      ) : (
        <>
          {codes.length > 1 ? (
            <LanguageFilter
              codes={codes}
              picked={picked}
              onPick={(code) => void navigate({ search: { language: code }, replace: true, resetScroll: false })}
            />
          ) : null}
          <OwnItemsFailure />
          <ol aria-label={t('books')} className='divide-y border-y'>
            {inLanguage(series.rows, picked).map((row, index, rows) => {
              const position = positionOf(row, language);
              // A printed label too long for the gutter, such as "Hors-série", stands above its books.
              const isLong = position.length > 4;
              const before = rows[index - 1];
              const isFirstUnnumbered = !position && before !== undefined && positionOf(before, language) !== '';
              return (
                <li key={row.position ?? row.editions[0]?.edition.id} className={cn('flex flex-wrap', isLong ? 'flex-col' : 'gap-x-3')}>
                  {isFirstUnnumbered ? <p className='w-full pt-4 text-sm font-medium text-muted-foreground'>{t('unnumbered')}</p> : null}
                  <p className={cn('pt-4 text-base font-semibold wrap-anywhere', isLong ? '-mb-1' : 'tabular w-9 shrink-0 sm:w-16')}>
                    <span className='sr-only'>{position ? t('position', { position }) : t('noPosition')}</span>
                    <span aria-hidden>{position}</span>
                  </p>
                  <ul className='min-w-0 flex-1'>
                    {row.editions.map(({ edition }) => (
                      <BookRow
                        key={edition.id}
                        edition={edition}
                        facts={facts(edition)}
                        onOpen={(linkId) => {
                          open(linkId, { entries: <SeriesBeside seriesId={series.id} language={picked} />, under: '/books/' });
                        }}
                      >
                        <Authors authors={edition.authors} />
                      </BookRow>
                    ))}
                  </ul>
                </li>
              );
            })}
          </ol>
        </>
      )}
    </>
  );
}

/** A Series in order, where you are in it. */
export function SeriesPage() {
  const { t } = useTranslation('series');
  const { seriesId } = route.useParams();
  const series = useSeries(seriesId);
  // The name from here too: the heading's own title is set before this one, and goes while renaming.
  useDocumentTitle(series.data?.name ?? t('title'));

  return (
    <div key={seriesId} className='flex w-full max-w-3xl min-w-0 flex-col gap-6'>
      <BackLink to='library' />
      <Loaded query={series} isOneThing>
        {(found) => <Books series={found} />}
      </Loaded>
    </div>
  );
}
