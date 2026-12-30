import '@/features/admin-catalogue/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { SeriesPage } from '@/features/admin-catalogue/SeriesPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/series/$seriesId')({
  component: SeriesPage,
});
