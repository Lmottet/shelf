import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/library-item/i18n';
import '@/features/stats/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { StatsPage } from '@/features/stats/StatsPage';
import { statsSearch } from '@/features/stats/year';

export const Route = createFileRoute('/_authenticated/_frame/stats')({
  validateSearch: statsSearch,
  component: Page,
});

function Page() {
  const { year } = Route.useSearch();
  const navigate = Route.useNavigate();
  return <StatsPage choice={year} onChoose={(choice) => void navigate({ search: { year: choice } })} />;
}
