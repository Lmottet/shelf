import { useMutation, useQuery } from '@tanstack/react-query';

import { answerMeeting, getMeeting, listMeetings } from '@shelf/contract';
import { meetingKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';

/** A Meeting with who answered, and the books it discusses. */
const meetingSubjects = ['meeting', 'answer', 'user', ...editionSubjects] as const;

export function useMeetings() {
  return useQuery({ meta: { shows: meetingSubjects }, queryKey: meetingKeys.list(), queryFn: ({ signal }) => unwrap(listMeetings({ signal })) });
}

/** One Meeting with who answered. */
export function useMeeting(id: string) {
  return useQuery({
    meta: { shows: meetingSubjects },
    queryKey: meetingKeys.detail(id),
    queryFn: ({ signal }) => unwrap(getMeeting(id, { signal })),
  });
}

/** Going or not. Pending until the Meeting has been read again, so the choice does not flicker. */
export function useAnswerMeeting(id: string) {
  return useMutation({
    meta: { modifies: ['answer'], awaited: true },
    scope: { id: `answer-${id}` },
    mutationFn: (isGoing: boolean) => unwrap(answerMeeting(id, { going: isGoing })),
  });
}
