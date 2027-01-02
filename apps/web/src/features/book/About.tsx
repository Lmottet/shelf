import { Fragment } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { positionWords } from '@/domain/series/position';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { textLink } from './Parts';
import { useWording } from './wording';

/** What the book is: its title, who wrote it, its Series and its facts. Changing any of it is in "Actions". */
export function Identity({ edition }: Readonly<{ edition: Edition }>) {
  const { t } = useTranslation(['book', 'domain']);
  const language = useLanguage();
  const { length, day } = useWording();
  const facts = [
    t(formatLabelKey(edition.format)),
    length(edition),
    edition.publication_year,
    edition.language ? languageName(edition.language, language) : null,
    edition.isbn13 ? t('isbn', { isbn: edition.isbn13 }) : null,
  ].filter((fact) => fact != null);

  return (
    <div className='flex min-w-0 flex-col gap-1.5'>
      <h1 className='text-2xl leading-tight font-semibold tracking-tight text-balance wrap-anywhere @xl:text-3xl'>{edition.title}</h1>
      {/* One line where it fits, and it wraps where it does not. */}
      <div className='flex flex-wrap items-baseline gap-x-4 gap-y-1'>
        {edition.authors.length > 0 ? (
          <p className='wrap-anywhere'>
            {edition.authors.map((author, index) => (
              <Fragment key={author.id}>
                {index > 0 ? ', ' : null}
                <Link to='/authors/$authorId' params={{ authorId: author.id }} className={textLink}>
                  {author.name}
                </Link>
              </Fragment>
            ))}
          </p>
        ) : null}
        {edition.series.map((entry) => {
          const position = positionWords(entry, language);
          return (
            <Link
              key={entry.series_id}
              to='/series/$seriesId'
              params={{ seriesId: entry.series_id }}
              className={`${textLink} touch-link text-sm wrap-anywhere`}
            >
              {position === '' ? entry.name : t('seriesEntry', { name: entry.name, position })}
            </Link>
          );
        })}
      </div>
      <p className='tabular text-sm wrap-anywhere text-muted-foreground'>{facts.join(' · ')}</p>
      {edition.is_manual && !edition.from_audible ? <p className='text-sm text-muted-foreground'>{t('byHand')}</p> : null}
      {edition.bnf_retrieved_on ? <p className='text-sm text-muted-foreground'>{t('bnf', { date: day(edition.bnf_retrieved_on) })}</p> : null}
    </div>
  );
}
