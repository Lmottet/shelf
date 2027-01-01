import { createFileRoute } from '@tanstack/react-router';

import { EditMeetingPage } from '@/features/meeting-editor/MeetingEditor';

export const Route = createFileRoute('/_authenticated/_frame/meetings/$meetingId_/edit')({
  component: EditMeetingPage,
});
