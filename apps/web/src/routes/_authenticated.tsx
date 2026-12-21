import { createFileRoute, Outlet } from '@tanstack/react-router';

import { requireSignedIn } from '@/lib/session';

/**
 * Every signed-in page sits under this route. It loads the User (`GET /me`) before any child
 * renders, so children read `context.me`; the router's pending component covers a cold API.
 */
export const Route = createFileRoute('/_authenticated')({
  beforeLoad: async ({ context, location, preload }) => ({ me: await requireSignedIn({ queryClient: context.queryClient, location, preload }) }),
  component: Outlet,
});
