import { createFileRoute, Outlet, redirect } from '@tanstack/react-router';

import { meQuery } from '@/lib/me';
import { takeReturnPath } from '@/lib/return-path';

/**
 * Every signed-in page sits under this route. It loads the User (`GET /me`) before any child
 * renders, so children read `context.me`; the router's pending component covers a cold API.
 */
export const Route = createFileRoute('/_authenticated')({
  beforeLoad: async ({ context, location, preload }) => {
    let me;
    try {
      // From the cache once loaded, so navigating costs no request; invalidating `meKeys.all`
      // (after `PATCH /me`) makes the next navigation fetch it again.
      me = await context.queryClient.query({ ...meQuery, staleTime: Infinity });
    } catch {
      // No Session, or no API: the User signs in again, then comes back here.
      throw redirect({ to: '/login', search: { redirect: location.href }, replace: true });
    }

    // #35: the display-name step goes here, before the return path is used, so that the step
    // can continue to it (`isDisplayNameMissing(me)` from @shelf/shared). The step's own route
    // sits under this one, so while on it skip both that redirect and `takeReturnPath()` below.

    if (!preload) {
      const returnPath = takeReturnPath();
      if (returnPath !== undefined && returnPath !== location.href) throw redirect({ href: returnPath, replace: true });
    }

    return { me };
  },
  component: Outlet,
});
