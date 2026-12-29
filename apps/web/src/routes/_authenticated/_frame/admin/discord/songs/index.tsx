import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { Songs } from '@/features/discord/songs/Songs';
import { textParam } from '@/utils/search-param';

const songsSearch = z.object({
  /** What the list is filtered by. */
  q: textParam,
});

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/songs/')({
  validateSearch: songsSearch,
  component: Songs,
});
