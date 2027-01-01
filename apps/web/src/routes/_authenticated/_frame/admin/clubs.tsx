import { createFileRoute } from '@tanstack/react-router';

import { AdminClubsPage } from '@/features/admin-clubs/AdminClubsPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/clubs')({
  component: AdminClubsPage,
});
