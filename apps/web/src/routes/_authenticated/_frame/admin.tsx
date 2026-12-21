import { createFileRoute, Outlet, redirect } from '@tanstack/react-router';

import { isAdmin } from '@shelf/shared';

/**
 * The Admin area: admits only Admins (from `/me`), sends everyone else home. This only spares
 * them a page they can't use; the API's own 403 is the real protection.
 */
export const Route = createFileRoute('/_authenticated/_frame/admin')({
  beforeLoad: ({ context }) => {
    if (!isAdmin(context.me)) throw redirect({ to: '/', replace: true });
  },
  component: Outlet,
});
