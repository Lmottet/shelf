import '@/features/admin-catalogue/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { AuthorPage } from '@/features/admin-catalogue/AuthorPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/authors/$authorId')({
  component: AuthorPage,
});
