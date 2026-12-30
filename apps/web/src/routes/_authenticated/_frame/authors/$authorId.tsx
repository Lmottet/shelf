import '@/capabilities/unsaved-changes/i18n';
import '@/features/author/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { preloadAuthor } from '@/domain/author/queries';
import { AuthorPage } from '@/features/author/AuthorPage';

export const Route = createFileRoute('/_authenticated/_frame/authors/$authorId')({
  loader: ({ context, params }) => {
    preloadAuthor(context.queryClient, params.authorId);
  },
  component: AuthorPage,
});
