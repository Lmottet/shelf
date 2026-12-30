import { useRef } from 'react';

import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { EmptyState } from '@/components/feedback/EmptyState';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { TitleNote } from '@/components/layout/TitleNote';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { finishedOn, isNarrowed, noFilters, tagsOn, type Criteria } from '@/features/shelves/criteria';
import { bookTitleId, focusBook } from '@/features/shelves/focus';
import { ShelfGrid } from '@/features/shelves/ShelfGrid';
import { refocusSearch, Toolbar } from '@/features/shelves/Toolbar';
import { useActiveFilters } from '@/features/shelves/use-active-filters';
import { useResultsInView } from '@/features/shelves/use-results-in-view';
import { useReturnToOpened } from '@/features/shelves/use-return-to-opened';
import { useLanguage } from '@/libs/i18n';
import { rememberedSort, rememberSort } from '@/libs/remembered-sort';

import { LibraryBeside } from './LibraryBeside';
import type { BookList } from './lists';
import { useShelved } from './use-shelved';

interface ShelvesProps {
  list: BookList;
  criteria: Criteria;
  onSearch: (change: Criteria) => void;
}

/** What each list asks to add. */
const searchToAdd = { library: {}, wishlist: { as: 'wishlist' } } as const;

/** My library or the Wishlist: the books on their shelves, searched, sorted and filtered in the browser. */
export function Shelves({ list, criteria, onSearch }: Readonly<ShelvesProps>) {
  const { t } = useTranslation('library');
  const items = useOwnItems();
  const { keep } = useBeside();
  const { name, sorts, Book } = list;
  const sort = sorts.find((one) => one === criteria.sort) ?? rememberedSort(name, sorts) ?? 'added';
  const language = useLanguage();

  const { listed, shown, keep: keepOnShelf } = useShelved(items.data ?? [], list.isListed, criteria, sort, language);
  const emptiedRef = useRef(false);
  const rememberOpened = useReturnToOpened(items.data !== undefined);
  const { resultsRef, ask } = useResultsInView(JSON.stringify({ ...criteria, sort }));

  const filters = useActiveFilters(criteria, tagsOn(listed, language));

  if (items.isPending) return <Loading />;
  if (items.isLoadingError) return <LoadFailure error={items.error} onRetry={() => void items.refetch()} />;

  /** For the button of an empty state: the last book shown was just removed, so focus would be lost. */
  const takeLostFocus = (element: HTMLElement | null) => {
    if (!element || !emptiedRef.current) return;
    emptiedRef.current = false;
    element.focus();
  };

  if (listed.length === 0) {
    return (
      <EmptyState message={t(`empty.${name}`)}>
        <Button asChild className='max-sm:h-11'>
          <Link to='/library/add' search={searchToAdd[name]} ref={takeLostFocus}>
            <Plus aria-hidden />
            {t('add')}
          </Link>
        </Button>
      </EmptyState>
    );
  }

  /** After a removal, on to the book that takes its place. */
  const focusAfter = (index: number) => {
    const next = shown[index + 1] ?? shown[index - 1];
    if (next) focusBook(next.id);
    else emptiedRef.current = true;
  };

  const count = isNarrowed(criteria) ? t('countMatching', { shown: shown.length, count: listed.length }) : t('count', { count: shown.length });
  const summary = [count, criteria.q?.trim() ? t('quoted', { q: criteria.q.trim() }) : null, ...filters.map((filter) => filter.name)]
    .filter(Boolean)
    .join(' · ');

  return (
    <div className='flex flex-col gap-6'>
      <TitleNote>
        <span>{t('count', { count: listed.length })}</span>
        <Button asChild size='sm' className='ml-auto max-sm:h-11'>
          <Link to='/library/add' search={searchToAdd[name]}>
            <Plus aria-hidden />
            {t('add')}
          </Link>
        </Button>
      </TitleNote>
      <Toolbar
        criteria={criteria}
        sort={sort}
        sorts={sorts}
        isEmpty={shown.length === 0}
        items={list.isFilterable ? listed : undefined}
        onChange={(change) => {
          ask();
          onSearch(change);
        }}
        onSort={(picked) => {
          ask();
          rememberSort(name, picked);
          onSearch({ sort: picked });
        }}
      />
      {/* Tall enough while narrowed that the toolbar stays stuck however few match. */}
      <div ref={resultsRef} className={isNarrowed(criteria) ? 'flex min-h-svh flex-col gap-4' : 'flex flex-col gap-4'}>
        {/* Where the eye is when filtering. Always there, so that what it then says is announced. */}
        <p role='status' className='tabular text-sm text-muted-foreground empty:sr-only'>
          {isNarrowed(criteria) ? count : null}
        </p>
        {/* A phone's sort button is an icon, and the sort is remembered: hidden from readers, who hear it on the button. */}
        {sort === 'added' ? null : (
          <p aria-hidden className='text-sm text-muted-foreground sm:hidden'>
            {t('toolbar.sort')} {t(`toolbar.sorts.${sort}`)}
          </p>
        )}
        {/* A sort that has nothing to go by leaves the order as it was: said, not left to guess. */}
        {sort === 'rating' && listed.every((item) => !item.rating) ? <p className='text-sm text-muted-foreground'>{t('noRatings')}</p> : null}
        {sort === 'finished' && listed.every((item) => !finishedOn(item)) ? <p className='text-sm text-muted-foreground'>{t('noFinished')}</p> : null}
        {shown.length === 0 ? (
          <EmptyState message={t('noMatch')}>
            <Button
              ref={takeLostFocus}
              variant='outline'
              className='max-sm:h-11'
              onClick={(event) => {
                refocusSearch(event);
                onSearch({ ...noFilters, q: undefined });
              }}
            >
              {t(`noMatchClear.${name}`)}
            </Button>
          </EmptyState>
        ) : (
          <ShelfGrid>
            {shown.map((item, index) => (
              <Book
                key={item.id}
                item={item}
                isFinishDateShown={sort === 'finished'}
                onOpen={() => {
                  rememberOpened(bookTitleId(item.id));
                  keep(<LibraryBeside ids={shown.map((one) => one.id)} summary={summary} />, '/books/');
                }}
                keepInPlace={() => {
                  keepOnShelf(item.id, index);
                }}
                onRemoved={() => {
                  focusAfter(index);
                }}
              />
            ))}
          </ShelfGrid>
        )}
      </div>
    </div>
  );
}
