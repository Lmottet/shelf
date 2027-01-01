import { createFileRoute } from '@tanstack/react-router';

import { ImportPage } from '@/features/import-audible/ImportPage';

export const Route = createFileRoute('/_authenticated/_frame/library/add/audible')({
  component: ImportPage,
});
