import '@/components/i18n';
import '@/features/display-name/i18n';

import { createFileRoute, redirect } from '@tanstack/react-router';

import { isDisplayNameMissing } from '@shelf/shared';

import { DisplayNameStep } from '@/features/display-name/DisplayNameStep';

/** The required display-name step, outside the frame: the signed-in guard sends a User without one here. */
export const Route = createFileRoute('/_authenticated/display-name')({
  beforeLoad: ({ context }) => {
    // Only for a User who has no name yet; the others have nothing to do here.
    if (!isDisplayNameMissing(context.me)) throw redirect({ to: '/', replace: true });
  },
  component: DisplayNameStep,
});
