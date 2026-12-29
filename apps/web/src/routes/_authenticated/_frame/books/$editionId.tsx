import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/book/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { BookPage } from '@/features/book/BookPage';
import { textParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/books/$editionId')({
  validateSearch: z.object({ with: textParam }),
  component: BookPage,
});
