import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { RandomReplies } from '@/features/discord/random-replies/RandomReplies';
import { textParam } from '@/utils/search-param';

const randomRepliesSearch = z.object({
  /** What the list is filtered by. */
  q: textParam,
});

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/random-replies/')({
  validateSearch: randomRepliesSearch,
  component: RandomReplies,
});
