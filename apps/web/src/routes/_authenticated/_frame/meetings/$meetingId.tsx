import '@/features/library-item/i18n';
import '@/features/meeting-view/i18n';
import '@/features/meetings/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { MeetingPage } from '@/features/meetings/MeetingPage';

export const Route = createFileRoute('/_authenticated/_frame/meetings/$meetingId')({
  component: MeetingPage,
});
