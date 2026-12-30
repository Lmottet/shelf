import '@/features/admin-catalogue/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { SuggestionsPage } from '@/features/admin-catalogue/SuggestionsPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/_tabs/suggestions')({
  component: SuggestionsPage,
});
