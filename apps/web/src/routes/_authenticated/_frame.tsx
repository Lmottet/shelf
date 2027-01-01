import { createFileRoute } from '@tanstack/react-router';

import { SignedInFrame } from '@/capabilities/navigation/SignedInFrame';
import { LargeProxy } from '@/capabilities/proxy-mascot/LargeProxy';
import { NotFound } from '@/components/feedback/NotFound';
import { LenderProvider } from '@/features/library-item/LenderAsk';
import { RunningTimerLink } from '@/features/library-item/RunningTimerLink';

function Frame() {
  return (
    <LenderProvider>
      <SignedInFrame status={<RunningTimerLink />} />
    </LenderProvider>
  );
}

/** Signed-in pages inside the frame (header with the user menu). Steps outside it sit next to this route. */
export const Route = createFileRoute('/_authenticated/_frame')({
  component: Frame,
  // An unknown path under a framed page (`/library/nope`) shows in the frame's <main>.
  notFoundComponent: () => <NotFound picture={<LargeProxy />} />,
});
