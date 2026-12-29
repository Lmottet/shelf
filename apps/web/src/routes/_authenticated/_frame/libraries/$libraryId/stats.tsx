import { createFileRoute } from '@tanstack/react-router';

import { MemberStats } from '@/features/member-library/MemberStats';
import { statsSearch } from '@/features/stats-view/year';

export const Route = createFileRoute('/_authenticated/_frame/libraries/$libraryId/stats')({
  validateSearch: statsSearch,
  component: Page,
});

function Page() {
  const { libraryId } = Route.useParams();
  const { year } = Route.useSearch();
  const navigate = Route.useNavigate();
  return <MemberStats libraryId={libraryId} choice={year} onChoose={(choice) => void navigate({ search: { year: choice } })} />;
}
