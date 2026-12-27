import { useId, type ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { errorMessageKey, type ApiError } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

import { matchesText } from './match-text';

interface ContentListProps<Entry> {
  title: string;
  /** Said when nothing was written yet. */
  empty: string;
  /** The link that creates an entry. */
  create: ReactNode;
  query: UseQueryResult<Entry[], ApiError>;
  /** What the filter looks in. */
  texts: (entry: Entry) => string[];
  /** One line of the list. */
  row: (entry: Entry) => ReactNode;
  filter: string;
  onFilter: (filter: string) => void;
}

/** The list page of one kind of content: a text filter over every entry, in the API's order. */
export function ContentList<Entry extends { id: string }>({
  title,
  empty,
  create,
  query,
  texts,
  row,
  filter,
  onFilter,
}: Readonly<ContentListProps<Entry>>) {
  const { t } = useTranslation(['discord', 'errors']);
  const id = useId();
  const shown = query.data?.filter((entry) => matchesText(filter, texts(entry))) ?? [];

  let body: ReactNode;
  if (query.isPending) body = <p className='text-muted-foreground'>{t('loading')}</p>;
  else if (query.isLoadingError)
    body = (
      <>
        <ErrorAlert>{t(errorMessageKey(query.error))}</ErrorAlert>
        <Button variant='outline' className='self-start' onClick={() => void query.refetch()}>
          {t('content.retry')}
        </Button>
      </>
    );
  else if (query.data.length === 0) body = <p className='text-muted-foreground'>{empty}</p>;
  else
    body = (
      <>
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={id}>{t('content.filter')}</Label>
          <Input
            id={id}
            type='search'
            value={filter}
            onChange={(event) => {
              onFilter(event.target.value);
            }}
          />
        </div>
        {shown.length === 0 ? (
          <p className='text-muted-foreground'>{t('content.noMatch')}</p>
        ) : (
          <ul aria-labelledby={`${id}-title`} className='flex flex-col divide-y'>
            {shown.map((entry) => (
              <li key={entry.id} className='py-3'>
                {row(entry)}
              </li>
            ))}
          </ul>
        )}
      </>
    );

  return (
    <section className='flex flex-col gap-3'>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <h2 id={`${id}-title`} className='font-serif text-2xl font-semibold'>
          {title}
        </h2>
        {create}
      </div>
      {body}
    </section>
  );
}
