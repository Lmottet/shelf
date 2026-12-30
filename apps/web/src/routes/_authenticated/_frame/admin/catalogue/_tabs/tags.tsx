import '@/features/admin-catalogue/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { TagsPage } from '@/features/admin-catalogue/TagsPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/catalogue/_tabs/tags')({
  component: TagsPage,
});
