import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { Triggers } from '@/features/discord/triggers/Triggers';
import { textParam } from '@/utils/search-param';

const triggersSearch = z.object({
  /** What the list is filtered by. */
  q: textParam,
});

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/triggers/')({
  validateSearch: triggersSearch,
  component: Triggers,
});
