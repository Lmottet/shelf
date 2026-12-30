import { useMutation, useQuery } from '@tanstack/react-query';

import { addSitting, getRunningSitting, listSittings, removeSitting, startSitting, stopSitting, updateSitting } from '@shelf/contract';
import type { NewSitting, SittingTimes } from '@shelf/contract/model';
import { ApiError, CLUB_TIME_ZONE, libraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

import { sittingSubjects, timerSubjects } from './subjects';

// Sittings: the timer on a Reading, and its past reading times.

/** Which Sitting, as the API addresses it. */
export interface SittingRef {
  itemId: string;
  readingId: string;
  sittingId: string;
}

/** An instant as the club's clock reads it, in the shape of a `datetime-local` field. */
export function toClubTime(at: string | number): string {
  const read = new Intl.DateTimeFormat('sv-SE', { timeZone: CLUB_TIME_ZONE, dateStyle: 'short', timeStyle: 'short' });
  return read.format(new Date(at)).replace(' ', 'T');
}

/** The instant the club's clock reads `typed`, as the API takes it. */
export function fromClubTime(typed: string): string {
  const wall = Date.parse(`${typed}Z`);
  const offset = (at: number) => Date.parse(`${toClubTime(at)}Z`) - at;
  // Twice: the offset that applies is the one at the instant, not at the wall time.
  return new Date(wall - offset(wall - offset(wall))).toISOString();
}

export function useRunningSitting() {
  return useQuery({
    meta: { shows: timerSubjects },
    queryKey: libraryKeys.runningSitting(),
    queryFn: ({ signal }) => unwrap(getRunningSitting({ signal })),
  });
}

export function useSittings(itemId: string, readingId: string) {
  return useQuery({
    meta: { shows: sittingSubjects },
    queryKey: libraryKeys.sittings(itemId, readingId),
    queryFn: ({ signal }) => unwrap(listSittings(itemId, readingId, { signal })),
  });
}

/** A change to Sittings. */
function useSittingWrite<Variables, Result>(mutationFn: (variables: Variables) => Promise<Result>) {
  return useMutation({
    // Waited for, so that the screen says what is true.
    meta: { modifies: ['sitting'], awaited: true },
    mutationFn,
  });
}

/** Starts the timer on a Reading, stopping the one running elsewhere first. */
export const useStartSitting = () =>
  useSittingWrite(async ({ itemId, readingId, running }: { itemId: string; readingId: string; running?: SittingRef }) => {
    if (running) {
      try {
        await unwrap(stopSitting(running.itemId, running.readingId, running.sittingId, {}));
      } catch (error) {
        // Stopped or removed from another device: there is nothing left to stop.
        const isGone = error instanceof ApiError && (error.code === 'sitting_stopped' || error.status === 404);
        if (!isGone) throw error;
      }
    }
    return unwrap(startSitting(itemId, readingId));
  });

export const useStopSitting = () =>
  useSittingWrite(({ itemId, readingId, sittingId, times = {} }: SittingRef & { times?: SittingTimes }) =>
    unwrap(stopSitting(itemId, readingId, sittingId, times)),
  );

export const useAddSitting = () =>
  useSittingWrite(({ itemId, readingId, sitting }: { itemId: string; readingId: string; sitting: NewSitting }) =>
    unwrap(addSitting(itemId, readingId, sitting)),
  );

export const useChangeSitting = () =>
  useSittingWrite(({ itemId, readingId, sittingId, times }: SittingRef & { times: SittingTimes }) =>
    unwrap(updateSitting(itemId, readingId, sittingId, times)),
  );

export const useRemoveSitting = () =>
  useSittingWrite(({ itemId, readingId, sittingId }: SittingRef) => unwrap(removeSitting(itemId, readingId, sittingId)));
