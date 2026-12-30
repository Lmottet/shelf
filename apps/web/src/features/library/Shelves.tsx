import { useRef } from 'react';

import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { TitleNote } from '@/components/layout/TitleNote';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { finishedOn, isNarrowed, noFilters, tagsOn, type Criteria } from '@/features/shelves/criteria';
import { bookTitleId, focusBook } from '@/features/shelves/focus';
import { NoMatch } from '@/features/shelves/NoMatch';
import { ShelfGrid } from '@/features/shelves/ShelfGrid';
import { SortLine } from '@/features/shelves/SortLine';
import { Toolbar } from '@/features/shelves/Toolbar';
import { useListWords } from '@/features/shelves/use-list-words';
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

  const { count, summary } = useListWords(criteria, tagsOn(listed, language), shown.length, listed.length);

  /** For the button of an empty state: the last book shown was just removed, so focus would be lost. */
  const takeLostFocus = (element: HTMLElement | null) => {
    if (!element || !emptiedRef.current) return;
    emptiedRef.current = false;
    element.focus();
  };

  const content = () => {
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
          {sort === 'added' ? null : <SortLine sort={t(`toolbar.sorts.${sort}`)} />}
          {/* A sort that has nothing to go by leaves the order as it was: said, not left to guess. */}
          {sort === 'rating' && listed.every((item) => !item.rating) ? <p className='text-sm text-muted-foreground'>{t('noRatings')}</p> : null}
          {sort === 'finished' && listed.every((item) => !finishedOn(item)) ? (
            <p className='text-sm text-muted-foreground'>{t('noFinished')}</p>
          ) : null}
          {shown.length === 0 ? (
            <NoMatch
              ref={takeLostFocus}
              clear={t(`noMatchClear.${name}`)}
              onClear={() => {
                onSearch({ ...noFilters, q: undefined });
              }}
            />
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
  };

  return <Loaded query={items}>{content}</Loaded>;
}
