import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { Guilds } from '@/features/discord/Guilds';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/')({
  component: Guilds,
});
