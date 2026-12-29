import '@/components/i18n';
import '@/features/book/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { BookPage } from '@/features/book/BookPage';

export const Route = createFileRoute('/_authenticated/_frame/books/$editionId')({
  component: BookPage,
});
