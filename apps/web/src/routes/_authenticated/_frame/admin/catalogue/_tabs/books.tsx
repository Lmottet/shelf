import '@/features/admin-catalogue/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { BooksPage } from '@/features/admin-catalogue/BooksPage';
import { textParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/_tabs/books')({
  validateSearch: z.object({ q: textParam }),
  component: Page,
});

function Page() {
  const { q } = Route.useSearch();
  const navigate = Route.useNavigate();
  return <BooksPage q={q} onSearch={(next) => void navigate({ search: { q: next }, replace: true, resetScroll: false })} />;
}
