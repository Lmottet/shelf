import { createFileRoute } from '@tanstack/react-router';

import { MeetingPage } from '@/features/admin-meetings/MeetingEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/meetings/$meetingId')({
  component: MeetingPage,
});
