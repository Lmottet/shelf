import { createFileRoute } from '@tanstack/react-router';

import { wishlistSearch, wishlistSorts } from '@/features/library/criteria';
import { Shelves } from '@/features/library/Shelves';

export const Route = createFileRoute('/_authenticated/_frame/library/_tabs/wishlist')({
  validateSearch: wishlistSearch,
  component: Page,
});

function Page() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  return (
    <Shelves
      list='wishlist'
      criteria={search}
      sorts={wishlistSorts}
      onSearch={(change) =>
        void navigate({
          search: (old) => wishlistSearch.parse({ ...old, ...change }),
          replace: true,
          resetScroll: false,
        })
      }
    />
  );
}
