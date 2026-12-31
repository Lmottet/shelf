import { createFileRoute } from '@tanstack/react-router';

import { statsSearch } from '@/features/stats-view/year';
import { StatsPage } from '@/features/stats/StatsPage';

export const Route = createFileRoute('/_authenticated/_frame/stats')({
  validateSearch: statsSearch,
  component: Page,
});

function Page() {
  const { year } = Route.useSearch();
  const navigate = Route.useNavigate();
  return <StatsPage choice={year} onChoose={(choice) => void navigate({ search: { year: choice } })} />;
}
