import { useId, type ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';
import { useNavigate, useSearch } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { AddressInput } from '@/components/base/AddressInput';
import { Loaded } from '@/components/feedback/Loaded';
import { Label } from '@/components/ui/label';
import { hasWords } from '@/utils/match-words';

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
  /** Headings the entries go under, in order. A group with nothing to show is left out. */
  groups?: { key: string; title: ReactNode; has: (entry: Entry) => boolean }[];
}

/** The list page of one kind of content: a text filter, kept in the address, over every entry, in the API's order. */
export function ContentList<Entry extends { id: string }>({ title, empty, create, query, texts, row, groups }: Readonly<ContentListProps<Entry>>) {
  const { t } = useTranslation('discord');
  const id = useId();
  const { q: filter = '' } = useSearch({ strict: false });
  const navigate = useNavigate();
  const shown = query.data?.filter((entry) => hasWords(filter, texts(entry))) ?? [];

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

  return (
    <section className='flex flex-col gap-3'>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <h2 id={`${id}-title`} className='font-serif text-2xl font-semibold'>
          {title}
        </h2>
        {create}
      </div>
      <Loaded query={query}>
        {(entries) =>
          entries.length === 0 ? (
            <p className='text-muted-foreground'>{empty}</p>
          ) : (
            <>
              <div className='flex flex-col gap-1.5'>
                <Label htmlFor={id}>{t('content.filter')}</Label>
                <AddressInput
                  id={id}
                  type='search'
                  value={filter}
                  onChange={(typed) => void navigate({ to: '.', search: { q: typed || undefined }, replace: true, resetScroll: false })}
                />
              </div>
              {shown.length === 0 ? <p className='text-muted-foreground'>{t('content.noMatch')}</p> : (grouped() ?? lines(shown, `${id}-title`))}
            </>
          )
        }
      </Loaded>
    </section>
  );
}
