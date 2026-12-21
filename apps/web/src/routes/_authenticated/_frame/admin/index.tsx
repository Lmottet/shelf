import { createFileRoute } from '@tanstack/react-router';

import { AdminHome } from '@/features/admin/AdminHome';

export const Route = createFileRoute('/_authenticated/_frame/admin/')({
  component: AdminHome,
});
