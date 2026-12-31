import { createFileRoute } from '@tanstack/react-router';

import { AdminMeetingsPage } from '@/features/admin-meetings/AdminMeetingsPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/meetings/')({
  component: AdminMeetingsPage,
});
