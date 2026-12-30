import { useTranslation } from 'react-i18next';

import type { LibraryItemView, Tag } from '@shelf/contract/model';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { useSpoilers, type Spoilers } from '@/components/base/spoilers';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loading } from '@/components/feedback/Loading';
import { TitleNote } from '@/components/layout/TitleNote';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { BeingRead } from '@/features/library-item/BeingRead';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useYours } from '@/features/library-item/yours';
import { YoursBadge } from '@/features/library-item/YoursBadge';
import { BookEntry } from '@/features/shelves/BookEntry';
import { isNarrowed, memberSorts, noFilters, select, tagsOn, wishlistSorts, type MemberCriteria } from '@/features/shelves/criteria';
import { bookTitleId } from '@/features/shelves/focus';
import { ShelfGrid } from '@/features/shelves/ShelfGrid';
import { refocusSearch, Toolbar } from '@/features/shelves/Toolbar';
import { useActiveFilters } from '@/features/shelves/use-active-filters';
import { useResultsInView } from '@/features/shelves/use-results-in-view';
import { useReturnToOpened } from '@/features/shelves/use-return-to-opened';
import { useLanguage } from '@/libs/i18n';
import { rememberedSort, rememberSort } from '@/libs/remembered-sort';

import { readingId } from './links';
import { MemberBeside } from './MemberBeside';
import { sorted } from './shelved';

type MemberSort = (typeof memberSorts)[number];
type Remember = ReturnType<typeof useReturnToOpened>;

interface MemberShelvesProps {
  libraryId: string;
  items: readonly LibraryItemView[];
  list: 'library' | 'wishlist';
  criteria: MemberCriteria;
  onSearch: (change: MemberCriteria) => void;
}

/** Says whether a book is among yours, owned or borrowed; for the lists that can leave those out. */
function useMineCheck(isOffered: boolean) {
  const own = useOwnItems();
  const mine = new Set(own.data?.filter((item) => item.ownership !== 'wishlist').map((item) => item.edition.id));
  return isOffered ? (item: { edition: { id: string } }) => mine.has(item.edition.id) : undefined;
}

/** The sort asked, else the one remembered for this list, and how to remember another. */
function memberSort(list: 'library' | 'wishlist', asked: MemberCriteria['sort']) {
  const sorts = list === 'library' ? memberSorts : wishlistSorts;
  const remembered = `member-${list}`;
  const sort: MemberSort = sorts.find((one) => one === asked) ?? rememberedSort(remembered, sorts) ?? 'added';
  return {
    sorts,
    sort,
    keepSort: (picked: string) => {
      const kept = sorts.find((one) => one === picked);
      if (kept) rememberSort(remembered, kept);
      return kept;
    },
  };
}

/** How many the list shows, and that with what was asked for, to head the list kept beside a book. */
function useListWords(criteria: MemberCriteria, tags: readonly Tag[], spoilers: Spoilers, shown: number, listed: number) {
  const { t } = useTranslation('library');
  // A spoiler Tag's name is not written where it cannot be blurred.
  const filters = useActiveFilters(
    criteria,
    tags.filter((tag) => !spoilers.isHidden(tag)),
  );
  const count = isNarrowed(criteria) ? t('countMatching', { shown, count: listed }) : t('count', { count: shown });
  const summary = [count, criteria.q?.trim() ? t('quoted', { q: criteria.q.trim() }) : null, ...filters.map((filter) => filter.name)]
    .filter(Boolean)
    .join(' · ');
  return { count, summary };
}

/** The sort in words on a phone, where its control shows none, and what sorting by rating lacks. */
function SortLine({ sort, hasRatings }: Readonly<{ sort: MemberSort; hasRatings: boolean }>) {
  const { t } = useTranslation('library');
  if (sort === 'added') return null;
  return (
    <>
      <p aria-hidden className='text-sm text-muted-foreground sm:hidden'>
        {t('toolbar.sort')} {sort === 'rating' ? t('toolbar.theirRating') : t(`toolbar.sorts.${sort}`)}
      </p>
      {!hasRatings && sort === 'rating' ? <p className='text-sm text-muted-foreground'>{t('noRatings')}</p> : null}
    </>
  );
}

/** A member's books or their Wishlist, read-only, on the same shelves as yours. */
export function MemberShelves({ libraryId, items, list, criteria, onSearch }: Readonly<MemberShelvesProps>) {
  const { t } = useTranslation(['library', 'memberLibrary']);
  const language = useLanguage();
  const isBooks = list === 'library';
  const { sorts, sort, keepSort } = memberSort(list, criteria.sort);
  const spoilers = useSpoilers();
  const isMine = useMineCheck(isBooks);
  const isAwaitingMine = useIsAwaitingMine(isBooks && Boolean(criteria.others));
  const remember = useReturnToOpened(true);
  const { resultsRef, ask } = useResultsInView(JSON.stringify({ ...criteria, sort }));

  const parts = sorted(items);
  const listed = isBooks ? parts.owned : parts.wished;
  const shown = select(listed, criteria, sort, language, isMine);
  const isAsked = isNarrowed(criteria);
  const { count, summary } = useListWords(criteria, tagsOn(listed, language), spoilers, shown.length, listed.length);
  const clear = isBooks ? t('noMatchClear.library') : t('noMatchClear.wishlist');

  return (
    <div className='flex flex-col gap-6'>
      {listed.length > 0 ? <TitleNote>{t('count', { count: listed.length })}</TitleNote> : null}
      {/* Out of the way of what a search or a filter finds. */}
      {!isAsked && isBooks && parts.reading.length > 0 ? <Reading libraryId={libraryId} reading={parts.reading} remember={remember} /> : null}
      {listed.length === 0 ? null : (
        <>
          <Toolbar
            criteria={criteria}
            sort={sort}
            sorts={sorts}
            isEmpty={shown.length === 0}
            items={isBooks ? listed : undefined}
            isMine={isMine}
            spoilers={spoilers}
            isTheirs
            // The sort goes its own way, among those offered here.
            onChange={({ sort: _, ...change }) => {
              ask();
              onSearch(change);
            }}
            onSort={(picked) => {
              ask();
              onSearch({ sort: keepSort(picked) });
            }}
          />
          <div ref={resultsRef} className={isAsked ? 'flex min-h-svh flex-col gap-4' : 'flex flex-col gap-4'}>
            <p role='status' className='tabular text-sm text-muted-foreground empty:sr-only'>
              {isAsked && !isAwaitingMine ? count : null}
            </p>
            <SortLine sort={sort} hasRatings={listed.some((item) => item.rating != null)} />
            <OwnItemsFailure />
            <Results
              isAwaitingMine={isAwaitingMine}
              clear={clear}
              onClear={() => {
                onSearch({ ...noFilters, q: undefined });
              }}
              libraryId={libraryId}
              shown={shown}
              summary={summary}
              spoilers={spoilers}
              remember={remember}
            />
          </div>
        </>
      )}
    </div>
  );
}

/** "Not in my books" cannot be answered before your books are read. */
function useIsAwaitingMine(isAsked: boolean) {
  const own = useOwnItems();
  return isAsked && !own.data;
}

/** The books the search and filters leave, or what says why there are none. */
function Results({
  isAwaitingMine,
  clear,
  onClear,
  ...books
}: Readonly<BooksProps & { isAwaitingMine: boolean; clear: string; onClear: () => void }>) {
  const own = useOwnItems();
  // A failure to read your books is said above.
  if (isAwaitingMine) return own.isLoadingError ? null : <Loading />;
  return books.shown.length === 0 ? <NoMatch clear={clear} onClear={onClear} /> : <Books {...books} />;
}

/** The books they are reading, above their shelves. */
function Reading({ libraryId, reading, remember }: Readonly<{ libraryId: string; reading: readonly LibraryItemView[]; remember: Remember }>) {
  const { t } = useTranslation('memberLibrary');
  const yoursOf = useYours();
  const { keep } = useBeside();

  return (
    <section aria-labelledby='reading-now' className='flex flex-col gap-3'>
      <h2 id='reading-now' className='font-serif text-2xl font-semibold tracking-tight'>
        {t('readingNow')}
      </h2>
      <ul className='grid gap-4 rounded-2xl border bg-card p-4 shadow-sm sm:p-5 md:grid-cols-2'>
        {reading.map((item) => (
          <BeingRead
            key={item.id}
            edition={item.edition}
            progress={item.progress}
            libraryId={libraryId}
            yours={yoursOf(item.edition.id)}
            linkId={readingId(item.id)}
            onOpen={() => {
              remember(readingId(item.id));
              const ids = reading.map((one) => one.id);
              keep(<MemberBeside libraryId={libraryId} ids={ids} summary={t('readingNow')} />, '/books/');
            }}
          />
        ))}
      </ul>
    </section>
  );
}

function NoMatch({ clear, onClear }: Readonly<{ clear: string; onClear: () => void }>) {
  const { t } = useTranslation('library');
  return (
    <EmptyState message={t('noMatch')}>
      <Button
        variant='outline'
        className='max-sm:h-11'
        onClick={(event) => {
          refocusSearch(event);
          onClear();
        }}
      >
        {clear}
      </Button>
    </EmptyState>
  );
}

interface BooksProps {
  libraryId: string;
  shown: readonly LibraryItemView[];
  summary: string;
  spoilers: Spoilers;
  remember: Remember;
}

function Books({ libraryId, shown, summary, spoilers, remember }: Readonly<BooksProps>) {
  const yoursOf = useYours();
  const { keep } = useBeside();

  return (
    <ShelfGrid>
      {shown.map((item) => {
        const yours = yoursOf(item.edition.id);
        return (
          <BookEntry
            key={item.id}
            item={item}
            theirs={{ libraryId, spoilers, yours: yours ? <YoursBadge mark={yours} /> : null }}
            onOpen={() => {
              remember(bookTitleId(item.id));
              const ids = shown.map((one) => one.id);
              keep(<MemberBeside libraryId={libraryId} ids={ids} summary={summary} />, '/books/');
            }}
          />
        );
      })}
    </ShelfGrid>
  );
}
