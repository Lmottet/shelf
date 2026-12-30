import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/book/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { preloadEdition } from '@/domain/edition/queries';
import { preloadMemberLibrary } from '@/domain/library-item/member';
import { BookPage } from '@/features/book/BookPage';
import { textParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/books/$editionId')({
  validateSearch: z.object({ with: textParam }),
  // Their copy cannot show without their Library.
  loaderDeps: ({ search }) => ({ libraryId: search.with }),
  loader: ({ context, params, deps }) => {
    preloadEdition(context.queryClient, params.editionId);
    if (deps.libraryId !== undefined) preloadMemberLibrary(context.queryClient, deps.libraryId);
  },
  component: BookPage,
});
