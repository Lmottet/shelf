import '@/features/admin/i18n';
import '@/components/i18n';
import '@/features/profile/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { ProfilePage } from '@/features/profile/ProfilePage';

export const Route = createFileRoute('/_authenticated/_frame/profile')({
  component: ProfilePage,
});
