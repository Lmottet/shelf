import '@/capabilities/unsaved-changes/i18n';
import '@/features/library-item/i18n';
import '@/features/series/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { SeriesPage } from '@/features/series/SeriesPage';
import { textParam } from '@/utils/search-param';

export const Route = createFileRoute('/_authenticated/_frame/series/$seriesId')({
  validateSearch: z.object({ language: textParam }),
  component: SeriesPage,
});
