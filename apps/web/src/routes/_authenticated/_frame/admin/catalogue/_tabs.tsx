import '@/features/admin/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { CatalogueLayout } from '@/features/admin/CatalogueLayout';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/_tabs')({
  component: CatalogueLayout,
});
