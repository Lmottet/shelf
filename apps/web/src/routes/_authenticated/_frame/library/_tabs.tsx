import '@/features/shelves/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { LibraryLayout } from '@/features/library/LibraryLayout';

export const Route = createFileRoute('/_authenticated/_frame/library/_tabs')({
  component: LibraryLayout,
});
