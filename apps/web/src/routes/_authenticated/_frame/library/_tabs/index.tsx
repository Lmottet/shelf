import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/shelves/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { myLibrary } from '@/features/library/lists';
import { Shelves } from '@/features/library/Shelves';
import { librarySearch } from '@/features/shelves/criteria';

export const Route = createFileRoute('/_authenticated/_frame/library/_tabs/')({
  validateSearch: librarySearch,
  component: Page,
});

function Page() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  return (
    <Shelves
      list={myLibrary}
      criteria={search}
      onSearch={(change) => void navigate({ search: (old) => ({ ...old, ...change }), replace: true, resetScroll: false })}
    />
  );
}
