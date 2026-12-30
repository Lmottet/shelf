import { useCallback, useRef, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, RunningSitting } from '@shelf/contract/model';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { byLastRecorded, isRecent } from '@/domain/library-item/reading';
import { useRunningSitting } from '@/domain/library-item/sittings';
import { nextMeetings } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';
import { SittingTimer } from '@/features/library-item/SittingTimer';
import { useQuietLines } from '@/libs/quiet-lines';

import { MeetingCard, MeetingPeek } from './NextMeeting';
import { Numbers } from './Numbers';
import { ReadingCard } from './ReadingCard';

const finishedLine = (item: OwnLibraryItem) => `finished:${item.current_reading?.id}`;

const isJustFinished = (item: OwnLibraryItem) => item.reading_status === 'finished' && isRecent(item.current_reading?.finished_on);

/**
 * The books on Home. What it holds is set when they are first read and only grows: a book logged or
 * finished keeps its place until you leave.
 */
function useHomeBooks(items: OwnLibraryItem[] | undefined) {
  // Finished lines said before this visit: those books are not brought back.
  const recent = (items ?? []).filter((item) => isJustFinished(item));
  const unsaid = useQuietLines(recent.map((item) => finishedLine(item)));
  const [held, setHeld] = useState<{ ids: string[]; elsewhere: ReadonlySet<string> } | null>(null);

  if (!items) return [];
  const byId = new Map(items.map((item) => [item.id, item]));
  if (!held) {
    const elsewhere = new Set(recent.filter((item) => unsaid.includes(finishedLine(item))).map((item) => item.id));
    const first = items.filter((item) => item.reading_status === 'reading' || elsewhere.has(item.id)).toSorted(byLastRecorded);
    setHeld({ ids: first.map((item) => item.id), elsewhere });
    return [];
  }
  // A later read may bring a book finished on another device.
  const late = recent.filter((item) => unsaid.includes(finishedLine(item)) && !held.elsewhere.has(item.id));
  const added = [...items.filter((item) => item.reading_status === 'reading'), ...late]
    .filter((item) => !held.ids.includes(item.id))
    .toSorted(byLastRecorded);
  if (added.length > 0 || late.length > 0) {
    setHeld({ ids: [...held.ids, ...added.map((item) => item.id)], elsewhere: new Set([...held.elsewhere, ...late.map((item) => item.id)]) });
  }

  return (
    held.ids
      .map((id) => byId.get(id))
      // One stopped here keeps its place too, so that it can be taken back.
      .filter((item): item is OwnLibraryItem => item !== undefined && item.reading_status !== 'not_started')
      .map((item) => ({ item, finishedElsewhere: held.elsewhere.has(item.id) }))
  );
}

/**
 * A timer running on a book that is not among those shown, once finished or stopped: it can still be
 * stopped here. It keeps its place until you leave.
 */
function useAwayTimer(shown: readonly { item: OwnLibraryItem }[]) {
  const sitting = useRunningSitting().data?.sitting;
  const [held, setHeld] = useState<RunningSitting | null>(null);
  if (sitting && sitting.id !== held?.id && shown.every(({ item }) => item.id !== sitting.item_id)) setHeld(sitting);
  return held && shown.every(({ item }) => item.id !== held.item_id) ? held : null;
}

function AwayTimer({ sitting, onDirty }: Readonly<{ sitting: RunningSitting; onDirty: (itemId: string, isDirty: boolean) => void }>) {
  const [setDirty] = useState(() => (isDirty: boolean) => {
    onDirty(`${sitting.item_id}:timer`, isDirty);
  });
  return (
    <SittingTimer
      itemId={sitting.item_id}
      readingId={null}
      title={sitting.title}
      onDirty={setDirty}
      frame={(timer) => (
        <section aria-label={sitting.title} className='flex flex-col items-start gap-2 rounded-2xl border bg-card p-3 shadow-sm sm:p-5'>
          <Link
            to='/books/$editionId'
            params={{ editionId: sitting.edition_id }}
            className='rounded-sm font-serif font-semibold wrap-anywhere focus-ring hover:underline'
          >
            {sitting.title}
          </Link>
          {timer}
        </section>
      )}
    />
  );
}

/** Said when there is no book to show: the way to get one. */
function NoBooks({ isLibraryEmpty }: Readonly<{ isLibraryEmpty: boolean }>) {
  const { t } = useTranslation('home');
  return (
    <EmptyState message={t(isLibraryEmpty ? 'emptyLibrary' : 'noneReading')}>
      <Button asChild variant={isLibraryEmpty ? 'default' : 'outline'} className='max-sm:h-11'>
        {isLibraryEmpty ? (
          <Link to='/library/add'>
            <Plus aria-hidden />
            {t('addBook')}
          </Link>
        ) : (
          <Link to='/library'>{t('toLibrary')}</Link>
        )}
      </Button>
    </EmptyState>
  );
}

/** Log where you are, see when the book club meets next, and how your own reading goes. */
export function Home() {
  const { t } = useTranslation('home');
  const items = useOwnItems();
  const meetings = useMeetings();
  const books = useHomeBooks(items.data);
  const away = useAwayTimer(books);
  const [openedAt] = useState(() => Date.now());
  const next = nextMeetings(meetings.data ?? [], openedAt);
  const dirtyRef = useRef(new Set<string>());
  const onDirty = useCallback((itemId: string, isDirty: boolean) => {
    if (isDirty) dirtyRef.current.add(itemId);
    else dirtyRef.current.delete(itemId);
  }, []);

  // The line at the top leads to the next one that is held, if there is one.
  const peeked = next.find((meeting) => !meeting.cancelled_at) ?? next[0];

  return (
    <div className='flex flex-col gap-4 sm:gap-6'>
      <UnsavedChangesGuard unsaved={() => dirtyRef.current.size > 0} />
      {/* A phone reads the Meeting line first. */}
      <div className='flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-between'>
        <PageTitle documentTitle={t('title')}>{t('heading')}</PageTitle>
        {peeked && books.length > 0 ? <MeetingPeek meeting={peeked} /> : null}
      </div>
      {away && items.data ? <AwayTimer sitting={away} onDirty={onDirty} /> : null}
      <Loaded query={items}>
        {(held) =>
          books.length === 0 ? (
            <NoBooks isLibraryEmpty={held.every((item) => item.ownership === 'wishlist' && item.reading_status === 'not_started')} />
          ) : (
            <ul className='grid gap-3 lg:grid-cols-2'>
              {books.map(({ item, finishedElsewhere }) => (
                <ReadingCard key={item.id} item={item} finishedElsewhere={finishedElsewhere} onDirty={onDirty} />
              ))}
            </ul>
          )
        }
      </Loaded>
      {/* Set apart from the books, which they are not one of. */}
      <div className='mt-2 grid items-start gap-3 empty:hidden sm:mt-4 lg:grid-cols-2'>
        <div className='flex flex-col gap-3 empty:hidden'>
          <Loaded query={meetings}>{() => next.map((meeting) => <MeetingCard key={meeting.id} meeting={meeting} />)}</Loaded>
        </div>
        <Numbers />
      </div>
    </div>
  );
}
