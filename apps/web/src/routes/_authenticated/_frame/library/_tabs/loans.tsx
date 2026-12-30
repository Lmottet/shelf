import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/library-item/i18n';
import '@/features/loans/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { Loans } from '@/features/loans/Loans';
import { textParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/library/_tabs/loans')({
  validateSearch: z.object({ q: textParam }),
  component: Page,
});

function Page() {
  const { q } = Route.useSearch();
  const navigate = Route.useNavigate();
  return <Loans q={q} onSearch={(typed) => void navigate({ search: { q: typed }, replace: true, resetScroll: false })} />;
}
