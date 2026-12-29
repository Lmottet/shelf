import '@/components/i18n';
import '@/features/group/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { GroupPage } from '@/features/group/GroupPage';
import { textParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/group')({
  validateSearch: z.object({ q: textParam }),
  component: Page,
});

function Page() {
  const { q } = Route.useSearch();
  const navigate = Route.useNavigate();
  return <GroupPage q={q} onSearch={(next) => void navigate({ search: { q: next }, replace: true, resetScroll: false })} />;
}
