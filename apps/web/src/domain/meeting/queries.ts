import { useMutation, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';

import {
  answerMeeting,
  cancelMeeting,
  clearMeetingAnswer,
  createMeeting,
  deleteMeeting,
  getMeeting,
  listMeetings,
  setMeetingAnswer,
  updateMeeting,
} from '@shelf/contract';
import type { Answer, Meeting, MeetingChanges, MeetingSummary, NewMeeting } from '@shelf/contract/model';
import { meetingKeys, meetingQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { replaceCached } from '@/libs/cache';
import { useForgetEntry } from '@/libs/forget-entry';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

/** A Meeting with who answered, and the books it discusses. */
const meetingSubjects = ['meeting', 'answer', 'user', 'club', ...editionSubjects] as const;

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

/** Announces a Meeting. Its page then draws what the API answered. */
export function useCreateMeeting() {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['meeting'] },
    mutationFn: (meeting: NewMeeting) => unwrap(createMeeting(meeting)),
    onSuccess: (meeting) => {
      queryClient.setQueryData(meetingQuery(meeting.id).queryKey, meeting);
    },
  });
}

/** Writes what a change of a Meeting answered into its read. */
function useShowMeeting() {
  const queryClient = useQueryClient();
  return (meeting: Meeting) => replaceCached(queryClient, meetingQuery(meeting.id).queryKey, meeting);
}

/** Changes what `changes` names, and leaves the rest. */
export function useUpdateMeeting(id: string) {
  const show = useShowMeeting();
  return useMutation({
    meta: { modifies: ['meeting'] },
    mutationFn: (changes: MeetingChanges) => unwrap(updateMeeting(id, changes)),
    onSuccess: show,
  });
}

export function useCancelMeeting(id: string) {
  const show = useShowMeeting();
  return useMutation({
    meta: { modifies: ['meeting'] },
    mutationFn: () => unwrap(cancelMeeting(id)),
    onSuccess: show,
  });
}

/**
 * Deletes a Meeting. `leave` runs before its page could read it again and find nothing; then it
 * goes from what is held.
 */
export function useDeleteMeeting(id: string, leave: () => Promise<unknown>) {
  const forget = useForgetEntry(id, { lists: meetingKeys.list(), detail: meetingQuery(id).queryKey });
  return useMutation({
    meta: { modifies: ['meeting'] },
    mutationFn: async () => {
      await unwrap(deleteMeeting(id));
    },
    onSuccess: () => forget(leave),
  });
}

/** A member's Answer as an Organiser sets it: `null` is no Answer. Nobody is told. */
export function useSetMeetingAnswer(id: string, userId: string) {
  return useMutation({
    meta: { modifies: ['answer'], awaited: true },
    scope: { id: `answer-${id}-${userId}` },
    mutationFn: (answer: Answer | null) =>
      unwrap(answer === null ? clearMeetingAnswer(id, userId) : setMeetingAnswer(id, userId, { going: answer === 'going' })),
  });
}
