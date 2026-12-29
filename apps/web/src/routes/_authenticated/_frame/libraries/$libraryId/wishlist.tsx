import { createFileRoute } from '@tanstack/react-router';

import { MemberWishlist } from '@/features/member-library/MemberBooks';
import { memberSearch } from '@/features/shelves/criteria';

export const Route = createFileRoute('/_authenticated/_frame/libraries/$libraryId/wishlist')({
  validateSearch: memberSearch,
  component: Page,
});

function Page() {
  const { libraryId } = Route.useParams();
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  return (
    <MemberWishlist
      libraryId={libraryId}
      criteria={search}
      onSearch={(change) => void navigate({ search: (old) => ({ ...old, ...change }), replace: true, resetScroll: false })}
    />
  );
}
