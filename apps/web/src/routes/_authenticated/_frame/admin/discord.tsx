import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { DiscordLayout } from '@/features/discord/DiscordLayout';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord')({
  component: DiscordLayout,
});
