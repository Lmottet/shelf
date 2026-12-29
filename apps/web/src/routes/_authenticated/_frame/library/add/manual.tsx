import '@/features/add-book/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { ManualPage } from '@/features/add-book/ManualPage';
import { digitsParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/library/add/manual')({
  validateSearch: z.object({ isbn: digitsParam }),
  component: ManualPage,
});
