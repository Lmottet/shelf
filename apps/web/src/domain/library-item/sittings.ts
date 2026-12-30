import { useMutation, useQuery } from '@tanstack/react-query';

import {
  addSitting,
  getRunningSitting,
  listSittings,
  pauseSitting,
  removeSitting,
  resumeSitting,
  startSitting,
  stopSitting,
  updateSitting,
} from '@shelf/contract';
import type { NewSitting, SittingStop, SittingTimes } from '@shelf/contract/model';
import { ApiError, libraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

import { sittingSubjects, timerSubjects } from './subjects';

// Sittings: the timer on a Reading, and its past reading times.

/** Which Sitting, as the API addresses it. */
export interface SittingRef {
  itemId: string;
  readingId: string;
  sittingId: string;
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

/** Starts the timer on a Reading, stopping the unfinished one elsewhere first, where its book then stands. */
export const useStartSitting = () =>
  // The stop it may make logs where the other book stands.
  useMutation({
    meta: { modifies: ['sitting', 'progress-entry'], awaited: true },
    mutationFn: async ({ itemId, readingId, running }: { itemId: string; readingId: string; running?: SittingRef & { position?: number } }) => {
      if (running) {
        try {
          await unwrap(stopSitting(running.itemId, running.readingId, running.sittingId, { position: running.position }));
        } catch (error) {
          // Stopped or removed from another device: there is nothing left to stop.
          const isGone = error instanceof ApiError && (error.code === 'sitting_stopped' || error.status === 404);
          if (!isGone) throw error;
        }
      }
      return unwrap(startSitting(itemId, readingId));
    },
  });

export const useStopSitting = () =>
  useMutation({
    meta: { modifies: ['sitting', 'progress-entry'], awaited: true },
    mutationFn: ({ itemId, readingId, sittingId, stop = {} }: SittingRef & { stop?: SittingStop }) =>
      unwrap(stopSitting(itemId, readingId, sittingId, stop)),
  });

export const usePauseSitting = () =>
  useSittingWrite(({ itemId, readingId, sittingId }: SittingRef) => unwrap(pauseSitting(itemId, readingId, sittingId)));

export const useResumeSitting = () =>
  useSittingWrite(({ itemId, readingId, sittingId }: SittingRef) => unwrap(resumeSitting(itemId, readingId, sittingId)));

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
