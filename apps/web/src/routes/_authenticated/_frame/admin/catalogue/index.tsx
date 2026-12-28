import { createFileRoute, redirect } from '@tanstack/react-router';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/')({
  beforeLoad: () => {
    throw redirect({ to: '/admin/catalogue/books', replace: true });
  },
});
