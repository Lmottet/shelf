import type { ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useAuthorSearch } from '@/domain/author/queries';
import { useSeriesSearch } from '@/domain/series/queries';

import { WithCount } from './WithCount';

/** As many as the API answers: there may be more. */
const MOST = 20;

export type Kind = 'author' | 'series';

export interface Named {
  id: string;
  name: string;
}

/** As a search answers it. */
interface Match extends Named {
  books: number;
}

export interface MatchesProps {
  /** What is searched for, not blank. */
  text: string;
  /** The one that is not to be offered. */
  without?: string;
  /** What a match is, inside its list item. */
  children: (match: Named) => ReactNode;
}

function Found({ kind, found, without, children }: Readonly<Omit<MatchesProps, 'text'> & { kind: Kind; found: UseQueryResult<Match[]> }>) {
  const { t } = useTranslation('adminCatalogue');
  if (found.isLoadingError) return <LoadFailure error={found.error} onRetry={() => void found.refetch()} />;
  if (!found.data) return <Loading />;
  const matches = found.data.filter((match) => match.id !== without);
  return (
    <div className='flex flex-col gap-2'>
      {/* What a search found is announced. */}
      <p role='status' className={matches.length === 0 ? undefined : 'sr-only'}>
        {matches.length === 0 ? t(`${kind}.none`) : t('search.found', { count: matches.length })}
      </p>
      {matches.length > 0 ? (
        <ul className='divide-y border-y'>
          {matches.map((match) => (
            <li key={match.id}>
              <WithCount books={match.books}>{children(match)}</WithCount>
            </li>
          ))}
        </ul>
      ) : null}
      {found.data.length >= MOST ? <p className='text-sm text-muted-foreground'>{t('search.more')}</p> : null}
    </div>
  );
}

function AuthorMatches({ text, ...props }: Readonly<MatchesProps>) {
  return <Found kind='author' found={useAuthorSearch(text)} {...props} />;
}

function SeriesMatches({ text, ...props }: Readonly<MatchesProps>) {
  return <Found kind='series' found={useSeriesSearch(text, { keepsPrevious: true })} {...props} />;
}

export const matchesOf = { author: AuthorMatches, series: SeriesMatches };
