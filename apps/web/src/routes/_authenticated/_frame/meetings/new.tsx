import { createFileRoute } from '@tanstack/react-router';

import { NewMeetingPage } from '@/features/meeting-editor/MeetingEditor';

export const Route = createFileRoute('/_authenticated/_frame/meetings/new')({
  validateSearch: (search: Record<string, unknown>) => ({ club: typeof search['club'] === 'string' ? search['club'] : '' }),
  component: NewMeetingPage,
});
