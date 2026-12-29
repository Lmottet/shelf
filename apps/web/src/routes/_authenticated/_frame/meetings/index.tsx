import '@/features/meeting-view/i18n';
import '@/features/meetings/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { MeetingsPage } from '@/features/meetings/MeetingsPage';

export const Route = createFileRoute('/_authenticated/_frame/meetings/')({
  component: MeetingsPage,
});
