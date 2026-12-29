import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { CommandReplies } from '@/features/discord/command-replies/CommandReplies';
import { textParam } from '@/utils/search-param';

const repliesSearch = z.object({
  /** What the list is filtered by. */
  q: textParam,
});

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/command-replies/')({
  validateSearch: repliesSearch,
  component: CommandReplies,
});
