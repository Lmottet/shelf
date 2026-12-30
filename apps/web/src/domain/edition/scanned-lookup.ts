import { lookupIsbn } from '@shelf/contract';
import type { LookupResult } from '@shelf/contract/model';
import { ApiError } from '@shelf/shared';

import { unwrap } from '@/libs/api';

// Scanned books are looked up by themselves: nobody is there to try again on each.

export const isNoAnswer = (error: unknown) => error instanceof ApiError && error.kind === 'network';
export const isTooMany = (error: unknown) => error instanceof ApiError && error.status === 429;

/** Resolves once the browser says it is online, or the lookup is no longer wanted. */
function untilOnline(signal: AbortSignal): Promise<void> {
  if (navigator.onLine || signal.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    const done = () => {
      removeEventListener('online', done);
      signal.removeEventListener('abort', done);
      resolve();
    };
    addEventListener('online', done);
    signal.addEventListener('abort', done);
  });
}

/** The lookups refused for being too many, one behind another: `last` is the end of the line. */
const line = { last: Promise.resolve() };

async function behind(previous: Promise<void>, milliseconds: number, signal: AbortSignal) {
  await previous;
  if (signal.aborted) return;
  await new Promise((resolve) => {
    setTimeout(resolve, milliseconds);
  });
}

/** Waits behind those already waiting, then as long as asked. One no longer wanted takes no time. */
function forTurn(milliseconds: number, signal: AbortSignal): Promise<void> {
  line.last = behind(line.last, milliseconds, signal);
  return line.last;
}

/** A lookup that waits for signal, and its turn when there are too many. */
export async function lookupWhenItCan(isbn: string, signal: AbortSignal): Promise<LookupResult> {
  for (;;) {
    await untilOnline(signal);
    signal.throwIfAborted();
    try {
      return await unwrap(lookupIsbn({ isbn }, { signal }));
    } catch (error) {
      if (isNoAnswer(error) && !navigator.onLine) continue;
      if (!(error instanceof ApiError && isTooMany(error))) throw error;
      // The limit lets one more through every 2 seconds.
      await forTurn((error.retryAfter ?? 2) * 1000, signal);
    }
  }
}
