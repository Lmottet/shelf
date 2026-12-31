import { createFileRoute } from '@tanstack/react-router';

import { preloadMeeting } from '@/domain/meeting/queries';
import { MeetingPage } from '@/features/meetings/MeetingPage';

export const Route = createFileRoute('/_authenticated/_frame/meetings/$meetingId')({
  loader: ({ context, params }) => {
    preloadMeeting(context.queryClient, params.meetingId);
  },
  component: MeetingPage,
});
