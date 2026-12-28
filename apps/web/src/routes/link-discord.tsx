import '@/components/i18n';
import '@/features/discord-link/i18n';

import { createFileRoute, redirect } from '@tanstack/react-router';

import { GuardError } from '@/components/feedback/CantReachShelf';
import { LinkDiscordPage } from '@/features/discord-link/LinkDiscordPage';
import { rememberedLinkRequest, rememberLinkRequest } from '@/libs/link-request';
import { requireSignedIn } from '@/libs/session/session';

// Not under `_authenticated`: its guard would send the whole address, token included, to /login.
export const Route = createFileRoute('/link-discord')({
  beforeLoad: async ({ context, location, preload }) => {
    if (!preload && location.hash !== '') {
      rememberLinkRequest(location.hash);
      throw redirect({ to: '/link-discord', replace: true });
    }
    await requireSignedIn({ ...context, location, preload });
    return { token: rememberedLinkRequest() };
  },
  errorComponent: GuardError,
  // In the main bundle with the route: with no network, its own chunk could not be fetched.
  codeSplitGroupings: [['component']],
  component: LinkDiscordPage,
});
