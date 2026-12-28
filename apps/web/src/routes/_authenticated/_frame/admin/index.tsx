import { createFileRoute, redirect } from '@tanstack/react-router';

export const Route = createFileRoute('/_authenticated/_frame/admin/')({
  beforeLoad: () => {
    throw redirect({ to: '/admin/meetings', replace: true });
  },
});
