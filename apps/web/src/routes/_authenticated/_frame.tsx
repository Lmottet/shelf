import { createFileRoute } from '@tanstack/react-router';

import { SignedInFrame } from '@/components/frame/SignedInFrame';

/** Signed-in pages inside the frame (header with the user menu). Steps outside it sit next to this route. */
export const Route = createFileRoute('/_authenticated/_frame')({
  component: SignedInFrame,
});
