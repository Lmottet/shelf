import type { UseQueryResult } from '@tanstack/react-query';

import type { CandidateView, Edition, LookupResult } from '@shelf/contract/model';

/** What there is to say of a looked up book. */
export type Lookup = { lookAgain: () => void } & (
  | { state: 'found'; edition: Edition }
  | { state: 'candidate'; candidate: CandidateView }
  | { state: 'not_found' }
  | { state: 'unavailable' }
  | { state: 'waiting' }
  | { state: 'failed'; error: Error }
);

export function lookupState({ data, error, fetchStatus, isFetching, refetch }: UseQueryResult<LookupResult>): Lookup {
  const lookAgain = () => void refetch();
  if (data === undefined) {
    // A failure shows once it has stopped trying.
    return error === null || isFetching ? { state: 'waiting', lookAgain } : { state: 'failed', error, lookAgain };
  }
  // Asked again after "couldn't check": on its way, as at first.
  const isAskedAgain = data.status === 'unavailable' && fetchStatus !== 'idle';
  if (isAskedAgain) return { state: 'waiting', lookAgain };
  if (data.status === 'found') return { state: 'found', edition: data.edition, lookAgain };
  if (data.status === 'candidate') return { state: 'candidate', candidate: data.candidate, lookAgain };
  return { state: data.status, lookAgain };
}
