import { createFileRoute, redirect } from '@tanstack/react-router';

import { LinkDiscordPage } from '@/features/discord-link/LinkDiscordPage';
import { rememberedLinkToken, rememberLinkToken } from '@/lib/link-token';
import { requireSignedIn } from '@/lib/session';

// Not under `_authenticated`: its guard would send the whole address, token included, to /login.
export const Route = createFileRoute('/link-discord')({
  beforeLoad: async ({ context, location, preload }) => {
    if (!preload && location.hash !== '') {
      rememberLinkToken(location.hash);
      throw redirect({ to: '/link-discord', replace: true });
    }
    await requireSignedIn({ ...context, location, preload });
    return { token: rememberedLinkToken() };
  },
  component: LinkDiscordPage,
});
