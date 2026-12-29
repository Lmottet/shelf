import '@/features/author/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { AuthorPage } from '@/features/author/AuthorPage';

export const Route = createFileRoute('/_authenticated/_frame/authors/$authorId')({
  component: AuthorPage,
});
