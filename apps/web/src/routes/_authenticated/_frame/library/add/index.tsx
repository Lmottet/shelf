import '@/features/add-book/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { AddBookPage } from '@/features/add-book/AddBookPage';
import { intentParam } from '@/features/add-book/intent';
import { digitsParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/library/add/')({
  validateSearch: z.object({ isbn: digitsParam, as: intentParam }),
  component: AddBookPage,
});
