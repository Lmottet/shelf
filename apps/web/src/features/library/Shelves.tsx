import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, Tag } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { TitleNote } from '@/components/TitleNote';
import { Button } from '@/components/ui/button';
import { shownLanguage } from '@/lib/i18n';

import { useBeside } from './Beside';
import { BookEntry } from './BookEntry';
import { isNarrowed, select, type Criteria, type Sort } from './criteria';
import { useOwnItems } from './items';
import { Toolbar } from './Toolbar';

const inList = {
  library: (item: OwnLibraryItem) => item.ownership !== 'wishlist',
  wishlist: (item: OwnLibraryItem) => item.ownership === 'wishlist',
};

const sortKey = (list: string) => `shelf.sort.${list}`;

/** The sort last picked on this list, if this browser kept it. */
function remembered(list: string, sorts: readonly Sort[]): Sort | undefined {
  try {
    const stored = localStorage.getItem(sortKey(list));
    return sorts.find((sort) => sort === stored);
  } catch {
    return undefined;
  }
}

function remember(list: string, sort: Sort) {
  try {
    localStorage.setItem(sortKey(list), sort);
  } catch {
    // Storage refused: the sort lasts as long as the address holds it.
  }
}

/** The Tags on these books, each once, by name. */
function tagsOn(items: readonly OwnLibraryItem[], language: string): Tag[] {
  const tags = Object.fromEntries(items.flatMap((item) => item.tags).map((tag) => [tag.id, tag]));
  return Object.values(tags).toSorted((a, b) => a.name.localeCompare(b.name, language));
}

interface ShelvesProps {
  list: 'library' | 'wishlist';
  criteria: Criteria;
  sorts: readonly Sort[];
  onSearch: (change: Criteria) => void;
}

/** My library or the Wishlist: the books on their shelves, searched, sorted and filtered in the browser. */
export function Shelves({ list, criteria, sorts, onSearch }: Readonly<ShelvesProps>) {
  const { t, i18n } = useTranslation(['library', 'errors', 'app']);
  const items = useOwnItems();
  const { keep } = useBeside();
  const sort = sorts.find((one) => one === criteria.sort) ?? remembered(list, sorts) ?? 'added';
  const language = shownLanguage(i18n);

  // The books keep their places until the search, the filters or the sort change, so that one just
  // started, finished or got stays under the pointer even when it no longer matches.
  const key = JSON.stringify({ ...criteria, sort });
  const [placed, setPlaced] = useState<{ key: string; ids: string[]; known: ReadonlySet<string> } | null>(null);
  const all = items.data;
  let current = placed;
  if (all && (current?.key !== key || all.some((item) => !current?.known.has(item.id)))) {
    current = {
      key,
      ids: select(
        all.filter((item) => inList[list](item)),
        criteria,
        sort,
        language,
      ).map((item) => item.id),
      known: new Set(all.map((item) => item.id)),
    };
    setPlaced(current);
  }

  if (items.isPending) {
    return (
      <p role='status' className='text-muted-foreground'>
        {t('app:loading')}
      </p>
    );
  }
  if (items.isLoadingError) {
    return (
      <div className='flex flex-col items-start gap-3'>
        <ErrorAlert>{t(errorMessageKey(items.error))}</ErrorAlert>
        <Button variant='outline' onClick={() => void items.refetch()}>
          {t('retry')}
        </Button>
      </div>
    );
  }

  const byId = new Map(items.data.map((item) => [item.id, item]));
  const shown = (current?.ids ?? []).flatMap((id) => byId.get(id) ?? []);
  const listed = items.data.filter((item) => inList[list](item));

  if (listed.length === 0 && shown.length === 0) {
    return (
      <div className='flex flex-col items-center gap-4 py-16 text-center'>
        <p className='font-serif text-lg'>{t(`empty.${list}`)}</p>
        <Button asChild>
          <Link to='/library/add'>
            <Plus aria-hidden />
            {t('add')}
          </Link>
        </Button>
      </div>
    );
  }

  return (
    <div className='flex flex-col gap-6'>
      <TitleNote>
        <span role='status'>
          {isNarrowed(criteria) ? t('countMatching', { shown: shown.length, count: listed.length }) : t('count', { count: shown.length })}
        </span>
      </TitleNote>
      <Toolbar
        criteria={criteria}
        sort={sort}
        sorts={sorts}
        tags={list === 'library' ? tagsOn(listed, language) : undefined}
        onChange={onSearch}
        onSort={(picked) => {
          remember(list, picked);
          onSearch({ sort: picked });
        }}
      />
      {shown.length === 0 ? (
        <div className='flex flex-col items-center gap-4 py-16 text-center'>
          <p>{t('noMatch')}</p>
          <Button
            variant='outline'
            onClick={() => {
              onSearch({ q: undefined, status: undefined, own: undefined, lent: undefined, tags: undefined, format: undefined });
            }}
          >
            {t('toolbar.clear')}
          </Button>
        </div>
      ) : (
        <ul className='-mx-2 grid grid-cols-[repeat(auto-fill,minmax(min(10rem,50%),1fr))] gap-y-10 overflow-x-clip pt-1 pb-2'>
          {shown.map((item) => (
            <BookEntry
              key={item.id}
              item={item}
              list={list}
              onOpen={() => {
                keep({ list, ids: shown.map((one) => one.id) });
              }}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
