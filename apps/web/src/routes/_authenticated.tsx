import '@/components/i18n';

import { createFileRoute, Outlet } from '@tanstack/react-router';

import { DirtyProvider } from '@/capabilities/unsaved-changes/Dirty';
import { GuardError } from '@/components/feedback/CantReachShelf';
import { requireSignedIn } from '@/libs/session/session';

/**
 * Every signed-in page sits under this route. It loads the User (`GET /me`) before any child
 * renders, so children read `context.me`; the router's pending component covers a cold API.
 */
export const Route = createFileRoute('/_authenticated')({
  beforeLoad: async ({ context, location, preload }) => ({ me: await requireSignedIn({ ...context, location, preload }) }),
  errorComponent: GuardError,
  // In the main bundle with the route: with no network, its own chunk could not be fetched.
  codeSplitGroupings: [['component']],
  component: SignedIn,
});

function SignedIn() {
  return (
    <DirtyProvider>
      <Outlet />
    </DirtyProvider>
  );
}
