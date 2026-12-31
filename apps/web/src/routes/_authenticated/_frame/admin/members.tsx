import { createFileRoute } from '@tanstack/react-router';

import { AdminMembersPage } from '@/features/admin-members/AdminMembersPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/members')({
  component: AdminMembersPage,
});
