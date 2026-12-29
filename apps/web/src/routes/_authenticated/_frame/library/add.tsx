import '@/features/add-book/i18n';
import '@/features/library-item/i18n';

import { createFileRoute, Outlet } from '@tanstack/react-router';

import { AddedProvider } from '@/features/add-book/Added';

export const Route = createFileRoute('/_authenticated/_frame/library/add')({
  component: Page,
});

/** What was added is kept across both pages that add, and dropped on leaving them. */
function Page() {
  return (
    <AddedProvider>
      <Outlet />
    </AddedProvider>
  );
}
