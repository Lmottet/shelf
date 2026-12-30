import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  addLibraryItem,
  addProgressEntry,
  createReading,
  getOwnLibraryBadges,
  getOwnLibraryStats,
  listBorrowedLoans,
  listItemLoans,
  listItemQuotes,
  listLibraryItems,
  listOwnFinishedReadings,
  removeLibraryItem,
  removeReadingGoal,
  setReadingGoal,
  updateLibraryItem,
  updateReading,
} from '@shelf/contract';
import type { AddItem, FinishedReading, LengthChange, LibraryStats, OwnLibraryItem, SetReadingGoal } from '@shelf/contract/model';
import { libraryKeys, ownItemsQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';

import { today } from './item';
import { badgeSubjects, finishedSubjects, itemSubjects, statsSubjects } from './subjects';

const ownItemsQuery = {
  ...ownItemsQueryOptions((signal) => unwrap(listLibraryItems({ signal }))),
  meta: { shows: itemSubjects, editions: (items: OwnLibraryItem[]) => items.map((item) => item.edition) },
};

/** Every item of your Library, Wishlist included. */
export function useOwnItems() {
  return useQuery(ownItemsQuery);
}

/** Your items as they are now, for a press that decides by them. */
export function useReadOwnItems() {
  const queryClient = useQueryClient();
  return () => queryClient.query({ ...ownItemsQuery, staleTime: 0 });
}

/**
 * Shows a saved change to one item at once (`null`: it is gone). The change then has what shows it
 * read again, and a read that fails leaves what was saved on screen.
 */
function useItemSaved(id: string) {
  const queryClient = useQueryClient();
  return async (change: (item: OwnLibraryItem) => OwnLibraryItem | null) => {
    await queryClient.cancelQueries({ queryKey: libraryKeys.ownItems() });
    queryClient.setQueryData(libraryKeys.ownItems(), (held) => held?.flatMap((item) => (item.id === id ? (change(item) ?? []) : item)));
  };
}

/** Starts a Reading dated today, filling the Length if given. */
export function useStartReading(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    meta: { modifies: ['library-item', 'reading', 'edition'] },
    mutationFn: (length?: LengthChange) => unwrap(createReading(item.id, { started_on: today(), length })),
    onSuccess: (reading, length) =>
      saved((held) => ({
        ...held,
        reading_status: 'reading',
        current_reading: reading,
        progress: null,
        edition: { ...held.edition, ...length },
      })),
  });
}

/** Finishes the Reading in progress, dated today. */
export function useFinishReading(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    // It stops the Reading's timer, which logs the end of the book.
    meta: { modifies: ['library-item', 'reading', 'sitting', 'progress-entry'] },
    mutationFn: (readingId: string) => unwrap(updateReading(item.id, readingId, { finished_on: today(), outcome: 'finished' })),
    onSuccess: (reading) => saved((held) => ({ ...held, reading_status: 'finished', current_reading: reading, progress: null })),
  });
}

/** Logs where a Reading stands today, in the unit of the book's Format. It starts and finishes nothing. */
export function useLogProgress(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    meta: { modifies: ['progress-entry'] },
    mutationFn: ({ readingId, position }: { readingId: string; position: number }) =>
      unwrap(addProgressEntry(item.id, readingId, { on: today(), position })),
    onSuccess: ({ unit, position, percent, on }) => saved((held) => ({ ...held, progress: { unit, position, percent, on } })),
  });
}

/** A year, or all time for `null`, as the API takes it. */
const ofYear = (year: number | null) => (year === null ? undefined : { year });

/** Your figures for a year, with its Reading goal if one is set; all time for `null`. */
export function useOwnStats(year: number | null) {
  return useQuery({
    meta: { shows: [...statsSubjects] },
    queryKey: libraryKeys.stats(year),
    queryFn: ({ signal }) => unwrap(getOwnLibraryStats(ofYear(year), { signal })),
  });
}

/** The books you finished in a year, or ever for `null`, newest first. */
export function useOwnFinished(year: number | null, { enabled = true } = {}) {
  return useQuery({
    meta: { shows: [...finishedSubjects], editions: (readings: FinishedReading[]) => readings.map((one) => one.edition) },
    queryKey: libraryKeys.finished(year),
    queryFn: ({ signal }) => unwrap(listOwnFinishedReadings(ofYear(year), { signal })),
    enabled,
  });
}

/** Shows a year's goal as just saved (`null`: removed). */
function useGoalSaved(year: number) {
  const queryClient = useQueryClient();
  return async (goal: SetReadingGoal | null) => {
    await queryClient.cancelQueries({ queryKey: libraryKeys.stats(year) });
    queryClient.setQueryData<LibraryStats>(libraryKeys.stats(year), (held) => {
      if (!held) return held;
      const progress = goal?.unit === 'pages' ? held.pages_read : held.books_finished;
      return { ...held, goal: goal && { ...goal, progress, reached_on: null } };
    });
  };
}

/** Sets or replaces a year's Reading goal. */
export function useSetGoal(year: number) {
  const saved = useGoalSaved(year);
  return useMutation({
    meta: { modifies: ['reading-goal'] },
    mutationFn: (goal: SetReadingGoal) => unwrap(setReadingGoal(year, goal)),
    onSuccess: (_, goal) => saved(goal),
  });
}

export function useRemoveGoal(year: number) {
  const saved = useGoalSaved(year);
  return useMutation({
    meta: { modifies: ['reading-goal'] },
    mutationFn: () => unwrap(removeReadingGoal(year)),
    onSuccess: () => saved(null),
  });
}

/** Your Streak and Badges. */
export function useOwnBadges() {
  return useQuery({
    meta: { shows: [...badgeSubjects] },
    queryKey: libraryKeys.badges(),
    queryFn: ({ signal }) => unwrap(getOwnLibraryBadges({ signal })),
  });
}

export function useRating(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    meta: { modifies: ['library-item'] },
    // In the order they were picked: the last one picked is the one kept.
    scope: { id: `rating-${item.id}` },
    mutationFn: (rating: number) => unwrap(updateLibraryItem(item.id, { rating })),
    onSuccess: (_, rating) => saved((held) => ({ ...held, rating })),
  });
}

/** A Wishlist entry becomes a book you own. `then` runs once it shows as yours. */
export function useGotIt(item: OwnLibraryItem, then: () => void) {
  const saved = useItemSaved(item.id);
  return useMutation({
    meta: { modifies: ['library-item'] },
    mutationFn: () => unwrap(updateLibraryItem(item.id, { ownership: 'owned' })),
    onSuccess: async () => {
      await saved((held) => ({ ...held, ownership: 'owned' }));
      then();
    },
  });
}

/** Takes an item out of your Library. `then` runs once it is gone from the list. */
export function useRemoveItem(item: OwnLibraryItem, then: () => void) {
  const saved = useItemSaved(item.id);
  return useMutation({
    meta: { modifies: ['library-item', 'reading', 'progress-entry', 'quote', 'loan'] },
    mutationFn: () => unwrap(removeLibraryItem(item.id)),
    onSuccess: async () => {
      await saved(() => null);
      then();
    },
  });
}

/**
 * What removing an item would lose for good, and whether a Loan of it is still open, whoever
 * recorded it. All of it read now, at the press: another device may have added to the item.
 */
export function useFindLosses(item: OwnLibraryItem) {
  const readItems = useReadOwnItems();
  return async () => {
    const [items, quotes, loans] = await Promise.all([readItems(), unwrap(listItemQuotes(item.id)), unwrap(listItemLoans(item.id))]);
    const now = items.find((held) => held.id === item.id) ?? item;
    // A Loan its lender recorded is theirs and stays: it is only said to be open.
    const theirs = now.ownership === 'borrowed' ? await unwrap(listBorrowedLoans()) : [];
    const losses = [
      now.rating ? ('rating' as const) : null,
      now.notes ? ('notes' as const) : null,
      now.tags.length > 0 ? ('tags' as const) : null,
      now.reading_status === 'not_started' ? null : ('readings' as const),
      quotes.length > 0 ? ('quotes' as const) : null,
      loans.length > 0 ? ('loans' as const) : null,
    ].filter((loss) => loss !== null);
    const isOpen = [...loans, ...theirs.filter((loan) => loan.borrowed_item_id === item.id)].some((loan) => !loan.returned_on);
    let openLoan: 'lent' | 'borrowed' | null = null;
    if (now.lent) openLoan = 'lent';
    else if (isOpen) openLoan = 'borrowed';
    return { losses, openLoan };
  };
}

/** Puts an Edition in your Library. It is in the list by the time this has answered. */
export function useAddItem() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['library-item'] },
    mutationFn: (item: AddItem) => unwrap(addLibraryItem(item)),
    onSuccess: async (item) => {
      await queryClient.cancelQueries({ queryKey: libraryKeys.ownItems() });
      queryClient.setQueryData(libraryKeys.ownItems(), (held) => held && [...held.filter((other) => other.id !== item.id), item]);
    },
  });
}

/** Changes how you have the item given, answered with it as saved. */
function useChangeOwnership(ownership: 'owned' | 'borrowed') {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['library-item'] },
    mutationFn: (id: string) => unwrap(updateLibraryItem(id, { ownership })),
    onSuccess: async (item) => {
      await queryClient.cancelQueries({ queryKey: libraryKeys.ownItems() });
      queryClient.setQueryData(libraryKeys.ownItems(), (held) => held?.map((other) => (other.id === item.id ? item : other)));
    },
  });
}

/** A Wishlist or borrowed item becomes one you own. */
export const useOwnAsOwned = () => useChangeOwnership('owned');

/** A Wishlist item becomes a borrowed one. The Loan, if any, is not this call's. */
export const useOwnAsBorrowed = () => useChangeOwnership('borrowed');
