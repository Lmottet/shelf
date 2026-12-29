import '@/components/i18n';
import '@/features/quotes/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { Quotes } from '@/features/quotes/Quotes';
import { quotesSearch } from '@/features/quotes/quotes';

export const Route = createFileRoute('/_authenticated/_frame/library/_tabs/quotes')({
  validateSearch: quotesSearch,
  component: Page,
});

function Page() {
  const { q, sort } = Route.useSearch();
  const navigate = Route.useNavigate();
  return (
    <Quotes q={q} sort={sort} onSearch={(change) => void navigate({ search: (old) => ({ ...old, ...change }), replace: true, resetScroll: false })} />
  );
}
