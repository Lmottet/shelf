import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { answerMeeting, getMeeting, listMeetings } from '@shelf/contract';
import { meetingKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useMeetings() {
  return useQuery({ queryKey: meetingKeys.list(), queryFn: ({ signal }) => unwrap(listMeetings({ signal })) });
}

/** One Meeting with who answered. */
export function useMeeting(id: string) {
  return useQuery({ queryKey: meetingKeys.detail(id), queryFn: ({ signal }) => unwrap(getMeeting(id, { signal })) });
}

/** Going or not. Pending until the Meeting has been read again, so the choice does not flicker. */
export function useAnswerMeeting(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    scope: { id: `answer-${id}` },
    mutationFn: (isGoing: boolean) => unwrap(answerMeeting(id, { going: isGoing })),
    // A refusal may mean the Meeting changed: read it again too.
    onSettled: () => queryClient.invalidateQueries({ queryKey: meetingKeys.all }),
  });
}
