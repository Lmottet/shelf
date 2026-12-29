import '@/components/i18n';
import '@/features/discord/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { Birthdays } from '@/features/discord/birthdays/Birthdays';
import { textParam } from '@/utils/search-param';

const birthdaysSearch = z.object({
  /** What the list is filtered by. */
  q: textParam,
});

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/birthdays/')({
  validateSearch: birthdaysSearch,
  component: Birthdays,
});
