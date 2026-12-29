import '@/components/i18n';
import '@/features/library/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { librarySearch } from '@/features/library/criteria';
import { myLibrary } from '@/features/library/lists';
import { Shelves } from '@/features/library/Shelves';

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
