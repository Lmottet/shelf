import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod';

import { RandomReplies } from '@/features/discord/random-replies/RandomReplies';

const randomRepliesSearch = z.object({
  /** What the list is filtered by. The router reads `?q=1` as a number. */
  q: z.coerce.string().optional().catch(undefined),
});

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/random-replies/')({
  validateSearch: randomRepliesSearch,
  component: RandomReplies,
});
