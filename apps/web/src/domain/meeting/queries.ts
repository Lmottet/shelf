import { useMutation, useQuery, type QueryClient } from '@tanstack/react-query';

import { answerMeeting, getMeeting, listMeetings } from '@shelf/contract';
import type { Meeting, MeetingSummary } from '@shelf/contract/model';
import { meetingKeys, meetingQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

/** A Meeting with who answered, and the books it discusses. */
const meetingSubjects = ['meeting', 'answer', 'user', ...editionSubjects] as const;

const booksOf = (meeting: Pick<Meeting, 'references'>) =>
  meeting.references.flatMap((reference) => (reference.kind === 'edition' ? [reference.edition] : []));

export function useMeetings() {
  return useQuery({
    meta: { shows: meetingSubjects, editions: (meetings: MeetingSummary[]) => meetings.flatMap((meeting) => booksOf(meeting)) },
    queryKey: meetingKeys.list(),
    queryFn: ({ signal }) => unwrap(listMeetings({ signal })),
  });
}

const meetingQuery = (id: string) => ({
  ...meetingQueryOptions(id, (signal) => unwrap(getMeeting(id, { signal }))),
  meta: { shows: meetingSubjects, editions: booksOf },
});

/** One Meeting with who answered. */
export function useMeeting(id: string) {
  return useQuery(meetingQuery(id));
}

export function preloadMeeting(queryClient: QueryClient, id: string) {
  preload(queryClient, meetingQuery(id));
}

/** Going or not. Pending until the Meeting has been read again, so the choice does not flicker. */
export function useAnswerMeeting(id: string) {
  return useMutation({
    meta: { modifies: ['answer'], awaited: true },
    scope: { id: `answer-${id}` },
    mutationFn: (isGoing: boolean) => unwrap(answerMeeting(id, { going: isGoing })),
  });
}
