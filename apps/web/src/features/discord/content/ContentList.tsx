import { useId, type ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { LoadFailure } from '@/components/LoadFailure';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

import { hasText } from './match-text';

interface ContentListProps<Entry> {
  title: string;
  /** Said when nothing was written yet. */
  empty: string;
  /** The link that creates an entry. */
  create: ReactNode;
  query: UseQueryResult<Entry[]>;
  /** What the filter looks in. */
  texts: (entry: Entry) => string[];
  /** One line of the list. */
  row: (entry: Entry) => ReactNode;
  filter: string;
  onFilter: (filter: string) => void;
  /** Headings the entries go under, in order. A group with nothing to show is left out. */
  groups?: { key: string; title: ReactNode; has: (entry: Entry) => boolean }[];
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
  groups,
}: Readonly<ContentListProps<Entry>>) {
  const { t } = useTranslation('discord');
  const id = useId();
  const shown = query.data?.filter((entry) => hasText(filter, texts(entry))) ?? [];

  const lines = (entries: Entry[], labelledBy: string) => (
    <ul aria-labelledby={labelledBy} className='flex flex-col divide-y'>
      {entries.map((entry) => (
        <li key={entry.id} className='py-3'>
          {row(entry)}
        </li>
      ))}
    </ul>
  );
  const grouped = () =>
    groups?.map((group) => {
      const entries = shown.filter((entry) => group.has(entry));
      if (entries.length === 0) return null;
      return (
        <div key={group.key} className='flex flex-col gap-1'>
          <h3 id={`${id}-${group.key}`} className='text-lg font-semibold'>
            {group.title}
          </h3>
          {lines(entries, `${id}-${group.key}`)}
        </div>
      );
    });

  let body: ReactNode;
  if (query.isPending) body = <p className='text-muted-foreground'>{t('loading')}</p>;
  else if (query.isLoadingError) body = <LoadFailure error={query.error} onRetry={() => void query.refetch()} />;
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
        {shown.length === 0 ? <p className='text-muted-foreground'>{t('content.noMatch')}</p> : (grouped() ?? lines(shown, `${id}-title`))}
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
