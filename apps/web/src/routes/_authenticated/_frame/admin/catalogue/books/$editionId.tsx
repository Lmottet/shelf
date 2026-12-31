import { createFileRoute } from '@tanstack/react-router';

import { BookPage } from '@/features/admin-catalogue/BookPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/books/$editionId')({
  component: BookPage,
});
