import { createFileRoute, Outlet, redirect } from '@tanstack/react-router';

import { isDisplayNameMissing } from '@shelf/shared';

import { meQuery } from '@/lib/me';
import { rememberReturnPath, takeReturnPath } from '@/lib/return-path';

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

    // A User picks a display name before anything else. The step sits under this route, so on it
    // neither send them there again nor use the return path: saving the name continues to it.
    const isOnDisplayNameStep = location.pathname === '/display-name';
    if (!isOnDisplayNameStep && isDisplayNameMissing(me)) {
      // Where they were going: a path kept from before Google, else this one.
      if (!preload) rememberReturnPath(takeReturnPath() ?? location.href);
      throw redirect({ to: '/display-name', replace: true });
    }

    if (!preload && !isOnDisplayNameStep) {
      const returnPath = takeReturnPath();
      if (returnPath !== undefined && returnPath !== location.href) throw redirect({ href: returnPath, replace: true });
    }

    return { me };
  },
  component: Outlet,
});
