import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import { Link, useRouter } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { TitleNote } from '@/components/layout/TitleNote';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { bookTitleId, focusBook } from '@/features/library-item/focus';
import { shownLanguage } from '@/libs/i18n';

import { BookEntry } from './BookEntry';
import { finishedOn, isNarrowed, noFilters, tagsOn, type Criteria, type ListName, type Sort } from './criteria';
import { LibraryBeside } from './LibraryBeside';
import { refocusSearch, Toolbar } from './Toolbar';
import { useActiveFilters } from './use-active-filters';
import { useShelved } from './use-shelved';

/** The book opened from each history entry, to give focus back to on return to it. */
const openedFrom = new Map<string, string>();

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

interface ShelvesProps {
  list: ListName;
  criteria: Criteria;
  sorts: readonly Sort[];
  onSearch: (change: Criteria) => void;
}

/** My library or the Wishlist: the books on their shelves, searched, sorted and filtered in the browser. */
export function Shelves({ list, criteria, sorts, onSearch }: Readonly<ShelvesProps>) {
  const { t, i18n } = useTranslation('library');
  const items = useOwnItems();
  const { keep } = useBeside();
  const sort = sorts.find((one) => one === criteria.sort) ?? remembered(list, sorts) ?? 'added';
  const language = shownLanguage(i18n);

  const { listed, shown, hold, keepGot } = useShelved(items.data ?? [], list, criteria, sort, language);
  const emptiedRef = useRef(false);
  const router = useRouter();
  const historyKey = () => router.state.location.state.__TSR_key ?? '';
  const [returnedTo] = useState(() => openedFrom.get(historyKey()));
  const isLoaded = items.data !== undefined;

  useEffect(() => {
    if (!isLoaded || !returnedTo) return;
    // The router restores the scroll position: focus must not move it.
    document.querySelector<HTMLElement>(`#${bookTitleId(returnedTo)}`)?.focus({ preventScroll: true });
  }, [isLoaded, returnedTo]);

  // Set by the toolbar alone: coming back to the list keeps its place.
  const isAskedRef = useRef(false);
  const resultsRef = useRef<HTMLDivElement>(null);
  const asked = JSON.stringify({ ...criteria, sort });
  useLayoutEffect(() => {
    const results = resultsRef.current;
    const toolbar = results?.previousElementSibling;
    if (!results || !toolbar || !isAskedRef.current) return;
    isAskedRef.current = false;
    // Scrolled past their start: bring the first results up to just under the toolbar.
    const above = results.getBoundingClientRect().top - toolbar.getBoundingClientRect().bottom;
    if (above < 0) window.scrollBy(0, above);
  }, [asked]);

  const filters = useActiveFilters(criteria, tagsOn(listed, language));

  if (items.isPending) return <Loading />;
  if (items.isLoadingError) return <LoadFailure error={items.error} onRetry={() => void items.refetch()} />;

  if (listed.length === 0) {
    return (
      <div className='flex flex-col items-center gap-4 py-16 text-center'>
        <p className='text-lg'>{t(`empty.${list}`)}</p>
        <Button asChild>
          <Link
            to='/library/add'
            ref={(link) => {
              // The last book was just removed: focus would be lost.
              if (!link || !emptiedRef.current) return;
              emptiedRef.current = false;
              link.focus();
            }}
          >
            <Plus aria-hidden />
            {t('add')}
          </Link>
        </Button>
      </div>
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
      <TitleNote>{t('count', { count: listed.length })}</TitleNote>
      <Toolbar
        criteria={criteria}
        sort={sort}
        sorts={sorts}
        isEmpty={shown.length === 0}
        items={list === 'library' ? listed : undefined}
        onChange={(change) => {
          isAskedRef.current = true;
          onSearch(change);
        }}
        onSort={(picked) => {
          isAskedRef.current = true;
          remember(list, picked);
          onSearch({ sort: picked });
        }}
      />
      {/* Tall enough while narrowed that the toolbar stays stuck however few match. */}
      <div ref={resultsRef} className={isNarrowed(criteria) ? 'flex min-h-svh flex-col gap-4' : 'flex flex-col gap-4'}>
        {/* Where the eye is when filtering. Always there, so that what it then says is announced. */}
        <p role='status' className='tabular text-sm text-muted-foreground empty:sr-only'>
          {isNarrowed(criteria) ? count : null}
        </p>
        {/* A sort that has nothing to go by leaves the order as it was: said, not left to guess. */}
        {sort === 'rating' && listed.every((item) => !item.rating) ? <p className='text-sm text-muted-foreground'>{t('noRatings')}</p> : null}
        {sort === 'finished' && listed.every((item) => !finishedOn(item)) ? <p className='text-sm text-muted-foreground'>{t('noFinished')}</p> : null}
        {shown.length === 0 ? (
          <div className='flex flex-col items-center gap-4 py-16 text-center'>
            <p>{t('noMatch')}</p>
            <Button
              variant='outline'
              className='max-sm:h-11'
              onClick={(event) => {
                refocusSearch(event);
                onSearch({ ...noFilters, q: undefined });
              }}
            >
              {t(`noMatchClear.${list}`)}
            </Button>
          </div>
        ) : (
          <ul className='-mx-2 grid grid-cols-3 gap-y-8 overflow-x-clip pt-1 pb-2 max-[22rem]:grid-cols-2 sm:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))]'>
            {shown.map((item, index) => (
              <BookEntry
                key={item.id}
                item={item}
                list={list}
                isFinishDateShown={sort === 'finished'}
                onOpen={() => {
                  openedFrom.set(historyKey(), item.id);
                  keep(<LibraryBeside ids={shown.map((one) => one.id)} summary={summary} />, '/books/');
                }}
                onAct={() => {
                  hold(item.id, index);
                }}
                onGot={() => {
                  keepGot(item.id);
                }}
                onRemoved={() => {
                  focusAfter(index);
                }}
              />
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
