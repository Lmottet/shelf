import '@/capabilities/unsaved-changes/i18n';
import '@/features/admin-members/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { AdminMembersPage } from '@/features/admin-members/AdminMembersPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/members')({
  component: AdminMembersPage,
});
