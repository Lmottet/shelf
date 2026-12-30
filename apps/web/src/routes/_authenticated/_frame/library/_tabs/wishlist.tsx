import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/shelves/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { wishlist } from '@/features/library/lists';
import { Shelves } from '@/features/library/Shelves';
import { wishlistSearch } from '@/features/shelves/criteria';

export const Route = createFileRoute('/_authenticated/_frame/library/_tabs/wishlist')({
  validateSearch: wishlistSearch,
  component: Page,
});

function Page() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  return (
    <Shelves
      list={wishlist}
      criteria={search}
      onSearch={(change) =>
        void navigate({
          // `Shelves` speaks of My library's criteria: keep only what the Wishlist's address holds.
          search: (old) => wishlistSearch.parse({ ...old, ...change }),
          replace: true,
          resetScroll: false,
        })
      }
    />
  );
}
